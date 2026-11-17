use std::{thread, time::Duration};

use tauri::{AppHandle, Emitter};

/// Event emitted every second with the number of seconds since startup.
pub const UPTIME_EVENT: &str = "uptime";

/// Starts a background thread that emits [`UPTIME_EVENT`] every second.
pub fn start_uptime_ticker(app: AppHandle) {
    thread::spawn(move || {
        let mut seconds: u64 = 0;
        loop {
            thread::sleep(Duration::from_secs(1));
            seconds += 1;
            if app.emit(UPTIME_EVENT, seconds).is_err() {
                break;
            }
        }
    });
}
