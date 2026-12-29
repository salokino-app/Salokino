//! The `salokino-smb://` protocol of libmpv (ADR-005): mpv reads a file of a
//! share through these callbacks. The URL holds the share and path only.

use std::{
    ffi::{CStr, c_char, c_int, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Mutex,
};

use libmpv2::Mpv;
use libmpv2_sys as sys;
use tauri::async_runtime::block_on;
use tokio::sync::watch;

use super::{Error, Location, READ_TIMEOUT, Session, URL_PREFIX};
use crate::library::credentials::SourceCredential;

const SCHEME: &str = "salokino-smb";
/// Within what every SMB2.1+ server grants to one read request.
const CHUNK: usize = 64 * 1024;

/// The login of the share `location`, or why it cannot be had.
pub type Login =
    Box<dyn Fn(&Location) -> Result<Option<SourceCredential>, Error> + Send + Sync + 'static>;
/// Told that a file could not be opened or read to the end.
pub type Failed = Box<dyn Fn(&Location, Error) + Send + Sync + 'static>;

/// What the protocol needs from the application.
pub struct Hooks {
    pub login: Login,
    pub failed: Failed,
}

/// What to hand to `loadfile` for a stored library path; `None` when the path
/// is not on a share.
pub fn mpv_url(path: &str) -> Option<String> {
    let rest = path.strip_prefix(URL_PREFIX)?;
    Some(format!("{SCHEME}://{}", rest.replace('\\', "/")))
}

struct Open {
    session: Session,
    file: smb::File,
}

struct Reader {
    open: Option<Open>,
    position: u64,
}

struct Cookie {
    hooks: &'static Hooks,
    location: Location,
    size: u64,
    reader: Mutex<Reader>,
    /// Set by mpv from another thread to abandon a blocked read.
    cancelled: watch::Sender<bool>,
}

async fn connect(hooks: &Hooks, location: &Location) -> Result<(Open, u64), Error> {
    let login = (hooks.login)(location)?;
    let session = Session::connect(location, login.as_ref()).await?;
    let (file, size) = session.open_file(&location.path).await?;
    Ok((Open { session, file }, size))
}

async fn disconnect(open: Open) {
    let _ = tokio::time::timeout(READ_TIMEOUT, open.file.close()).await;
    open.session.close().await;
}

/// Registers the protocol on `mpv`. `hooks` are kept for the life of the
/// process, as is mpv.
pub fn register(mpv: &Mpv, hooks: Hooks) -> Result<(), String> {
    let hooks: &'static Hooks = Box::leak(Box::new(hooks));
    let scheme = std::ffi::CString::new(SCHEME).map_err(|e| e.to_string())?;
    // SAFETY: `hooks` live forever and are `Sync`; mpv copies the name.
    let status = unsafe {
        sys::mpv_stream_cb_add_ro(
            mpv.ctx.as_ptr(),
            scheme.as_ptr(),
            std::ptr::from_ref(hooks).cast_mut().cast(),
            Some(open),
        )
    };
    if status < 0 {
        return Err("the network share protocol could not be registered".into());
    }
    Ok(())
}

unsafe extern "C" fn open(
    user_data: *mut c_void,
    uri: *mut c_char,
    info: *mut sys::mpv_stream_cb_info,
) -> c_int {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the pointer given to `register`, and mpv's C string.
        let (hooks, uri) = unsafe { (&*user_data.cast::<Hooks>(), CStr::from_ptr(uri).to_str()) };
        let location = uri
            .ok()
            .and_then(|uri| uri.strip_prefix(SCHEME)?.strip_prefix("://"))
            .and_then(|rest| Location::parse(&format!("{URL_PREFIX}{rest}")))?;
        let (open, size) = block_on(connect(hooks, &location))
            .map_err(|error| (hooks.failed)(&location, error))
            .ok()?;
        let cookie = Box::new(Cookie {
            hooks,
            location,
            size,
            reader: Mutex::new(Reader {
                open: Some(open),
                position: 0,
            }),
            cancelled: watch::Sender::new(false),
        });
        // SAFETY: `info` is valid for the duration of this call.
        unsafe {
            (*info).cookie = Box::into_raw(cookie).cast();
            (*info).read_fn = Some(read);
            (*info).seek_fn = Some(seek);
            (*info).size_fn = Some(size_of_stream);
            (*info).close_fn = Some(close);
            (*info).cancel_fn = Some(cancel);
        }
        Some(())
    }))
    .ok()
    .flatten()
    .map_or(sys::mpv_error_MPV_ERROR_LOADING_FAILED, |()| 0)
}

/// Reads at the current position; after a failure, once more on a new session
/// (ADR-020). The caller bounds the whole, retry included.
async fn read_at(cookie: &Cookie, reader: &mut Reader, buffer: &mut [u8]) -> Result<usize, Error> {
    let mut retried = false;
    loop {
        let open = match reader.open.take() {
            Some(open) => open,
            None => connect(cookie.hooks, &cookie.location).await?.0,
        };
        match open
            .file
            .read_block(buffer, reader.position, None, false)
            .await
        {
            Ok(count) => {
                reader.open = Some(open);
                reader.position += count as u64;
                return Ok(count);
            }
            // The failed handle is dropped, not reused.
            Err(_) if !retried => retried = true,
            Err(_) => return Err(Error::Offline),
        }
    }
}

unsafe extern "C" fn read(cookie: *mut c_void, buffer: *mut c_char, length: u64) -> i64 {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the cookie made by `open`; `buffer` holds `length` bytes.
        let (cookie, buffer) = unsafe {
            (
                &*cookie.cast::<Cookie>(),
                std::slice::from_raw_parts_mut(
                    buffer.cast::<u8>(),
                    usize::try_from(length).unwrap_or(CHUNK).min(CHUNK),
                ),
            )
        };
        let mut reader = cookie.reader.lock().ok()?;
        if reader.position >= cookie.size {
            return Some(0);
        }
        let mut cancelled = cookie.cancelled.subscribe();
        let count = block_on(async {
            tokio::select! {
                // Abandoned by mpv itself, so not a failure to report.
                _ = cancelled.wait_for(|cancelled| *cancelled) => None,
                count = tokio::time::timeout(READ_TIMEOUT, read_at(cookie, &mut reader, buffer)) =>
                    Some(count.unwrap_or(Err(Error::Offline))),
            }
        })?
        .map_err(|error| (cookie.hooks.failed)(&cookie.location, error))
        .ok()?;
        i64::try_from(count).ok()
    }))
    .ok()
    .flatten()
    .unwrap_or(-1)
}

unsafe extern "C" fn seek(cookie: *mut c_void, offset: i64) -> i64 {
    // SAFETY: the cookie made by `open`.
    let cookie = unsafe { &*cookie.cast::<Cookie>() };
    match (cookie.reader.lock(), u64::try_from(offset)) {
        (Ok(mut reader), Ok(position)) => {
            reader.position = position;
            offset
        }
        _ => i64::from(sys::mpv_error_MPV_ERROR_GENERIC),
    }
}

unsafe extern "C" fn size_of_stream(cookie: *mut c_void) -> i64 {
    // SAFETY: the cookie made by `open`.
    unsafe { &*cookie.cast::<Cookie>() }.size as i64
}

unsafe extern "C" fn cancel(cookie: *mut c_void) {
    // SAFETY: the cookie made by `open`.
    unsafe { &*cookie.cast::<Cookie>() }
        .cancelled
        .send_replace(true);
}

unsafe extern "C" fn close(cookie: *mut c_void) {
    // SAFETY: mpv calls this once, after every other callback.
    let cookie = unsafe { Box::from_raw(cookie.cast::<Cookie>()) };
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Ok(mut reader) = cookie.reader.lock()
            && let Some(open) = reader.open.take()
        {
            // Not waited for: a dead server must not hold mpv back.
            tauri::async_runtime::spawn(disconnect(open));
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_mpv_the_path_without_any_login() {
        assert_eq!(
            mpv_url("smb://nas:1445/demo\\Films/a.mkv").unwrap(),
            "salokino-smb://nas:1445/demo/Films/a.mkv"
        );
        assert_eq!(mpv_url("/films/a.mkv"), None);
    }
}
