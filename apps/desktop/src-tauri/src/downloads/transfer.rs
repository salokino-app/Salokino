//! Copying one resource into a temporary file, checked for completeness.

use std::{io::Write, time::Duration};

use reqwest::{StatusCode, header, redirect};
use tokio::sync::watch;

use crate::{
    library::{credentials::SourceCredential, podcasts::web_url},
    smb::{Location, Session},
};

/// How long a transfer may give nothing before it is abandoned.
const STALL: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 5;
const CHUNK: usize = 64 * 1024;

pub enum From {
    Share {
        location: Location,
        login: Option<SourceCredential>,
    },
    Web(String),
}

/// Why a transfer did not end with a complete file; shown to the user.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Cancelled,
    Failed(String),
}

fn failed(message: impl Into<String>) -> Failure {
    Failure::Failed(message.into())
}

fn interrupted() -> Failure {
    failed("The transfer was interrupted before the end of the file.")
}

/// Where the bytes go: counts them, keeps within the limit and reports.
pub struct Sink<'a> {
    pub file: &'a mut dyn Write,
    /// Bytes this copy may take within the storage limit.
    pub room: u64,
    pub done: u64,
    /// Told the bytes written and the expected size.
    pub progress: &'a mut dyn FnMut(u64, u64),
}

impl Sink<'_> {
    fn expect(&mut self, total: u64) -> Result<(), Failure> {
        if total > self.room {
            return Err(failed("Not enough room within the download storage limit."));
        }
        (self.progress)(0, total);
        Ok(())
    }

    fn write(&mut self, bytes: &[u8], total: u64) -> Result<(), Failure> {
        self.done += bytes.len() as u64;
        if self.done > self.room {
            return Err(failed("Not enough room within the download storage limit."));
        }
        self.file.write_all(bytes).map_err(write_failure)?;
        (self.progress)(self.done, total);
        Ok(())
    }
}

fn write_failure(error: std::io::Error) -> Failure {
    if matches!(
        error.kind(),
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded
    ) {
        failed("The disk is full.")
    } else {
        failed(format!("The file could not be written: {error}"))
    }
}

/// Runs `work` unless the job is cancelled or nothing comes for too long.
async fn step<T>(
    cancel: &mut watch::Receiver<bool>,
    work: impl Future<Output = T>,
) -> Result<T, Failure> {
    tokio::select! {
        _ = cancel.wait_for(|cancelled| *cancelled) => Err(Failure::Cancelled),
        result = tokio::time::timeout(STALL, work) => result.map_err(|_| interrupted()),
    }
}

/// Copies the whole resource into `sink`, or says why not.
pub async fn run(
    from: From,
    sink: &mut Sink<'_>,
    cancel: &mut watch::Receiver<bool>,
) -> Result<(), Failure> {
    match from {
        From::Share { location, login } => share(&location, login.as_ref(), sink, cancel).await,
        From::Web(address) => web(&address, sink, cancel).await,
    }
}

async fn share(
    location: &Location,
    login: Option<&SourceCredential>,
    sink: &mut Sink<'_>,
    cancel: &mut watch::Receiver<bool>,
) -> Result<(), Failure> {
    let session = step(cancel, Session::connect(location, login))
        .await?
        .map_err(|e| failed(e.to_string()))?;
    let result = async {
        let (file, total) = step(cancel, session.open_file(&location.path))
            .await?
            .map_err(|e| failed(e.to_string()))?;
        sink.expect(total)?;
        let mut buffer = vec![0; CHUNK];
        while sink.done < total {
            let count = step(cancel, file.read_block(&mut buffer, sink.done, None, false))
                .await?
                .map_err(|_| interrupted())?;
            if count == 0 {
                return Err(interrupted());
            }
            sink.write(&buffer[..count], total)?;
        }
        // The original must not have changed while it was copied.
        let (_, after) = step(cancel, session.open_file(&location.path))
            .await?
            .map_err(|e| failed(e.to_string()))?;
        if after != total || sink.done != total {
            return Err(failed("The file changed while it was downloaded."));
        }
        Ok(())
    }
    .await;
    session.close().await;
    result
}

/// Follows redirects only to addresses that would have been accepted.
fn client() -> Result<reqwest::Client, Failure> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .user_agent("Salokino ( https://github.com/salokino-app/salokino )")
        .redirect(redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > MAX_REDIRECTS {
                attempt.error("too many redirects")
            } else if web_url(attempt.url().as_str()).is_none() {
                attempt.error("redirect refused")
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|_| failed("The download could not be started."))
}

async fn web(
    address: &str,
    sink: &mut Sink<'_>,
    cancel: &mut watch::Receiver<bool>,
) -> Result<(), Failure> {
    let url = web_url(address).ok_or_else(|| failed("Only http and https files can be saved."))?;
    // Errors can quote the address, which may hold a private token.
    let unreachable = |_| failed("The server could not be reached or refused the request.");
    let mut response = step(cancel, client()?.get(url.as_str()).send())
        .await?
        .map_err(unreachable)?;
    if response.status() != StatusCode::OK {
        return Err(failed(format!(
            "The server answered {}.",
            response.status().as_u16()
        )));
    }
    let header = |name| {
        response
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    };
    if header(header::CONTENT_TYPE).starts_with("text/html") {
        return Err(failed("The server sent a web page instead of the file."));
    }
    let length = response.content_length();
    // Without a length or chunks, a cut connection looks like the end.
    if length.is_none() && !header(header::TRANSFER_ENCODING).contains("chunked") {
        return Err(failed(
            "The server does not say where the file ends, so it cannot be checked.",
        ));
    }
    let total = length.unwrap_or(0);
    sink.expect(total)?;
    while let Some(bytes) = step(cancel, response.chunk())
        .await?
        .map_err(|_| interrupted())?
    {
        sink.write(&bytes, total)?;
    }
    if length.is_some_and(|length| length != sink.done) || sink.done == 0 {
        return Err(interrupted());
    }
    Ok(())
}
