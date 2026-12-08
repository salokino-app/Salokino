//! warp HTTPS/WSS probe for ADR-006. warp has no TLS server, so the accept
//! loop is tokio-rustls + hyper-util around the warp service.

use std::{error::Error, net::SocketAddr, time::Duration};

use futures_util::{SinkExt, StreamExt};
use hyper_util::{
    rt::TokioExecutor,
    server::conn::auto::Builder,
    service::TowerToHyperService,
};
use probe_support::{EVENT, TlsMaterial, TOKEN, generate_tls, server_config};
use serde_json::json;
use tokio::{
    net::TcpListener,
    sync::{broadcast, watch},
    task::JoinSet,
};
use tokio_rustls::TlsAcceptor;
use warp::{
    Filter, Rejection, Reply,
    http::StatusCode,
    ws::{Message, WebSocket, Ws},
};

#[derive(Clone)]
struct AppState {
    shutdown: broadcast::Sender<()>,
}

pub struct RunningServer {
    pub addr: SocketAddr,
    pub tls: TlsMaterial,
    stop: watch::Sender<bool>,
    join: tokio::task::JoinHandle<()>,
}

pub async fn start() -> Result<RunningServer, Box<dyn Error + Send + Sync>> {
    let tls = generate_tls();
    let acceptor = TlsAcceptor::from(server_config(&tls));
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let addr = listener.local_addr()?;
    let (shutdown, _) = broadcast::channel(8);
    let state = AppState {
        shutdown: shutdown.clone(),
    };
    let service = warp::service(routes(state));
    let (stop, mut stop_rx) = watch::channel(false);

    let join = tokio::spawn(async move {
        let mut connections = JoinSet::new();
        loop {
            tokio::select! {
                _ = stop_rx.changed() => break,
                accepted = listener.accept() => {
                    let (tcp, _) = match accepted {
                        Ok(pair) => pair,
                        Err(_) => continue,
                    };
                    let acceptor = acceptor.clone();
                    let service = service.clone();
                    connections.spawn(async move {
                        let Ok(stream) = acceptor.accept(tcp).await else {
                            return;
                        };
                        let io = hyper_util::rt::TokioIo::new(stream);
                        let service = TowerToHyperService::new(service);
                        let _ = Builder::new(TokioExecutor::new())
                            .serve_connection_with_upgrades(io, service)
                            .await;
                    });
                }
            }
        }

        drop(listener);
        let _ = shutdown.send(());
        let deadline = tokio::time::Instant::now() + Duration::from_secs(1);
        while !connections.is_empty() {
            match tokio::time::timeout_at(deadline, connections.join_next()).await {
                Ok(Some(_)) => {}
                _ => {
                    connections.abort_all();
                    break;
                }
            }
        }
        while connections.join_next().await.is_some() {}
    });

    println!("listening on https://{addr}");
    Ok(RunningServer {
        addr,
        tls,
        stop,
        join,
    })
}

impl RunningServer {
    /// Close WSS sessions with 1001, stop accepting and release the listener.
    pub async fn shutdown(self) {
        let _ = self.stop.send(true);
        let _ = tokio::time::timeout(Duration::from_secs(5), self.join).await;
    }
}

fn routes(
    state: AppState,
) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    let navigation = warp::path!("api" / "v1" / "navigation")
        .and(warp::post())
        .and(authenticated())
        .map(|| StatusCode::NO_CONTENT);

    let events = warp::path!("api" / "v1" / "events")
        .and(warp::get())
        .and(authenticated())
        .and(warp::ws())
        .map(move |ws: Ws| {
            let state = state.clone();
            ws.on_upgrade(move |socket| events_socket(socket, state))
        });

    navigation.or(events).recover(handle_rejection)
}

fn authenticated() -> impl Filter<Extract = (), Error = Rejection> + Clone {
    warp::header::optional::<String>("authorization")
        .and_then(|value: Option<String>| async move {
            let valid = value
                .as_deref()
                .and_then(|value| value.strip_prefix("Bearer "))
                .is_some_and(|value| value == TOKEN);
            if valid {
                Ok(())
            } else {
                Err(warp::reject::custom(Unauthorized))
            }
        })
        .untuple_one()
}

async fn events_socket(ws: WebSocket, state: AppState) {
    let (mut tx, mut rx) = ws.split();
    let mut shutdown = state.shutdown.subscribe();
    if tx.send(Message::text(EVENT)).await.is_err() {
        return;
    }

    loop {
        tokio::select! {
            _ = shutdown.recv() => {
                let _ = tx.send(Message::close_with(1001u16, "shutting down")).await;
                break;
            }
            message = rx.next() => match message {
                Some(Ok(message)) if message.is_ping() => {
                    let _ = tx.send(Message::pong(message.as_bytes().to_vec())).await;
                }
                Some(Ok(message)) if message.is_close() => break,
                Some(Ok(_)) => {}
                Some(Err(_)) | None => break,
            }
        }
    }
}

#[derive(Debug)]
struct Unauthorized;

impl warp::reject::Reject for Unauthorized {}

async fn handle_rejection(err: Rejection) -> Result<impl Reply, Rejection> {
    let response = if err.find::<Unauthorized>().is_some() {
        warp::reply::with_header(
            warp::reply::with_status(
                warp::reply::json(&json!({
                    "error": {
                        "code": "invalid_token",
                        "message": "Pair this device again to control the TV."
                    }
                })),
                StatusCode::UNAUTHORIZED,
            ),
            "www-authenticate",
            "Bearer",
        )
        .into_response()
    } else {
        warp::reply::with_status(
            warp::reply::json(&json!({
                "error": { "code": "not_found", "message": "Unknown path." }
            })),
            StatusCode::NOT_FOUND,
        )
        .into_response()
    };
    Ok(response)
}