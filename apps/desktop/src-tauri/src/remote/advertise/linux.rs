//! Registration with the Avahi daemon over D-Bus. The entry lives as long as
//! our bus connection; it is registered again when Avahi restarts or the name
//! is taken.

use std::{sync::mpsc, thread, time::Duration};

use zbus::{
    blocking::{Connection, Proxy},
    zvariant::OwnedObjectPath,
};

use super::{SERVICE_TYPE, Service};

const AVAHI: &str = "org.freedesktop.Avahi";
const CHECK_EVERY: Duration = Duration::from_secs(10);
/// Avahi's `AVAHI_ENTRY_GROUP_COLLISION` and `_FAILURE`.
const COLLISION: i32 = 3;
const FAILURE: i32 = 4;

/// Keeps the service announced until dropped.
pub struct Advertiser {
    stop: mpsc::Sender<()>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Advertiser {
    pub fn start(app: &str, tls_name: &str, port: u16) -> Self {
        let (app, tls_name) = (app.to_owned(), tls_name.to_owned());
        let (stop, stopped) = mpsc::channel();
        let thread = thread::spawn(move || run(&app, &tls_name, port, &stopped, CHECK_EVERY));
        Self {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Advertiser {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn server(connection: &Connection) -> zbus::Result<Proxy<'_>> {
    Proxy::new(connection, AVAHI, "/", "org.freedesktop.Avahi.Server")
}

fn group(connection: &Connection, path: OwnedObjectPath) -> zbus::Result<Proxy<'_>> {
    Proxy::new(connection, AVAHI, path, "org.freedesktop.Avahi.EntryGroup")
}

fn register(connection: &Connection, service: &Service) -> zbus::Result<OwnedObjectPath> {
    let path: OwnedObjectPath = server(connection)?.call("EntryGroupNew", &())?;
    let entry = group(connection, path.clone())?;
    let txt: Vec<Vec<u8>> = service
        .attributes()
        .iter()
        .map(|(key, value)| format!("{key}={value}").into_bytes())
        .collect();
    let added: zbus::Result<()> = entry.call(
        "AddService",
        // Every interface and protocol; Avahi picks the domain and host.
        &(
            -1i32,
            -1i32,
            0u32,
            service.instance.as_str(),
            SERVICE_TYPE,
            "",
            "",
            service.port,
            txt,
        ),
    );
    let committed: zbus::Result<()> = added.and_then(|()| entry.call("Commit", &()));
    if let Err(error) = committed {
        let _: zbus::Result<()> = entry.call("Free", &());
        return Err(error);
    }
    Ok(path)
}

fn run(app: &str, tls_name: &str, port: u16, stopped: &mpsc::Receiver<()>, every: Duration) {
    let connection = match Connection::system() {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("the TV is not announced on the network: no system bus: {error}");
            return;
        }
    };
    let mut service = None;
    let mut entry: Option<OwnedObjectPath> = None;
    let mut reported = false;
    loop {
        let state = entry.clone().map(|path| {
            group(&connection, path).and_then(|group| group.call::<_, _, i32>("GetState", &()))
        });
        match state {
            Some(Ok(state)) if state != COLLISION && state != FAILURE => reported = false,
            // Not registered yet, or lost with a restarted daemon.
            other => {
                if let Some(path) = entry.take() {
                    let _ = group(&connection, path)
                        .and_then(|group| group.call::<_, _, ()>("Free", &()));
                }
                let collided = matches!(other, Some(Ok(COLLISION)));
                let attempt = (|| -> zbus::Result<(Service, OwnedObjectPath)> {
                    let server = server(&connection)?;
                    let mut next = match &service {
                        Some(service) => Service::clone(service),
                        None => {
                            let host: String = server.call("GetHostName", &())?;
                            Service::new(app, &host, tls_name, port)
                        }
                    };
                    if collided {
                        next.instance =
                            server.call("GetAlternativeServiceName", &(next.instance.as_str(),))?;
                    }
                    let path = register(&connection, &next)?;
                    Ok((next, path))
                })();
                match attempt {
                    Ok((next, path)) => {
                        service = Some(next);
                        entry = Some(path);
                    }
                    Err(error) => {
                        if !reported {
                            eprintln!(
                                "the TV is not announced on the network, is Avahi running? {error}"
                            );
                            reported = true;
                        }
                    }
                }
            }
        }
        if stopped.recv_timeout(every) != Err(mpsc::RecvTimeoutError::Timeout) {
            return;
        }
    }
}
