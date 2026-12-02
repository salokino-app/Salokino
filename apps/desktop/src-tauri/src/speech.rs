//! Spike for #43: speaks live-region announcements on Linux.
//!
//! Orca reads focus changes in the WebKitGTK webview, but ignores its live
//! regions: it handles their events with its generic GTK script. As the
//! fallback in ADR-019, announcements are sent to speech-dispatcher, the
//! speech server Orca itself uses, so they share its voice and queue.

/// Speaks `text` if a screen reader is running. Does nothing elsewhere:
/// on Windows, NVDA is expected to read the webview's live regions.
///
/// Sync commands run on the main thread, which also draws the video: the
/// checks and the speech-dispatcher round trips run on a worker thread, so
/// a slow speech server never freezes playback. One thread keeps the order.
#[tauri::command]
pub fn announce(text: String) {
    #[cfg(target_os = "linux")]
    linux::queue(text);
    #[cfg(not(target_os = "linux"))]
    let _ = text;
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::net::UnixStream,
        path::PathBuf,
        process::Command,
        sync::{OnceLock, mpsc},
        thread,
        time::Duration,
    };

    /// Hands `text` to the announcement thread, started on first use.
    pub fn queue(text: String) {
        static SENDER: OnceLock<mpsc::Sender<String>> = OnceLock::new();
        let sender = SENDER.get_or_init(|| {
            let (sender, receiver) = mpsc::channel::<String>();
            // If the thread cannot start, the receiver is dropped and every
            // send below fails quietly: announcements are best effort.
            let _ = thread::Builder::new()
                .name("announce".into())
                .spawn(move || {
                    for text in receiver {
                        if screen_reader_enabled()
                            && let Err(error) = speak(&text)
                        {
                            eprintln!("speech-dispatcher: {error}");
                        }
                    }
                });
            sender
        });
        let _ = sender.send(text);
    }

    /// True when Orca runs. GNOME sets `ScreenReaderEnabled` on the
    /// accessibility bus only when Orca is turned on from its settings, not
    /// when it is started by hand, so a running `orca` process counts too.
    fn screen_reader_enabled() -> bool {
        orca_running() || screen_reader_flag()
    }

    fn orca_running() -> bool {
        std::fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| {
                std::fs::read_to_string(entry.path().join("comm"))
                    .is_ok_and(|name| name.trim_end() == "orca")
            })
    }

    /// A real implementation would use a D-Bus crate.
    fn screen_reader_flag() -> bool {
        Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.a11y.Bus",
                "--object-path",
                "/org/a11y/bus",
                "--method",
                "org.freedesktop.DBus.Properties.Get",
                "org.a11y.Status",
                "ScreenReaderEnabled",
            ])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).contains("true"))
            .unwrap_or(false)
    }

    fn socket_path() -> PathBuf {
        if let Ok(path) = std::env::var("SPEECHD_ADDRESS")
            && let Some(path) = path.strip_prefix("unix_socket:")
        {
            return PathBuf::from(path);
        }
        let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
        PathBuf::from(runtime).join("speech-dispatcher/speechd.sock")
    }

    /// Sends one message over SSIP, the speech-dispatcher text protocol.
    fn speak(text: &str) -> std::io::Result<()> {
        let mut stream = UnixStream::connect(socket_path())?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut reader = BufReader::new(stream.try_clone()?);

        let mut send = |line: &str| -> std::io::Result<String> {
            stream.write_all(line.as_bytes())?;
            stream.write_all(b"\r\n")?;
            // Replies end with a line whose code is followed by a space.
            let mut reply = String::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line)? == 0 {
                    break;
                }
                let done = line.as_bytes().get(3) == Some(&b' ');
                reply.push_str(&line);
                if done {
                    break;
                }
            }
            Ok(reply)
        };

        send("SET SELF CLIENT_NAME user:salokino:announcements")?;
        // "message" waits for Orca's current speech instead of cutting it.
        send("SET SELF PRIORITY message")?;
        send("SPEAK")?;
        // A line holding a single dot ends the message, so dots are doubled.
        let body: Vec<String> = text
            .lines()
            .map(|line| {
                if line.starts_with('.') {
                    format!(".{line}")
                } else {
                    line.to_owned()
                }
            })
            .collect();
        send(&format!("{}\r\n.", body.join("\r\n")))?;
        send("QUIT")?;
        Ok(())
    }
}
