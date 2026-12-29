//! Stops playback after a chosen time (#92). The host's timer does the waiting,
//! and cancels it on profile change, disable, update, uninstall and quit, so
//! the extension keeps no state of its own.
use salokino_guest::{Error, Value, guest, host, json};

const TIMER: &str = "sleep";
const MINUTES: [u64; 4] = [15, 30, 60, 90];

fn tile() -> Result<Value, Error> {
    let remaining = host("timer.get", json!({"id": TIMER}))?["remaining_ms"].as_u64();
    Ok(match remaining {
        Some(ms) => json!({
            "title": "Sleep timer",
            "body": {"kind": "countdown", "label": "Playback stops in", "remaining_ms": ms},
            "actions": [{"id": "cancel", "label": "Cancel sleep timer"}],
        }),
        None => json!({
            "title": "Sleep timer",
            "body": {"kind": "text", "text": "Off. Choose when playback should stop."},
            "actions": MINUTES.map(|minutes| json!({
                "id": minutes.to_string(),
                "label": format!("Stop after {minutes} minutes"),
            })),
        }),
    })
}

fn action(action: &str) -> Result<Value, Error> {
    if action == "cancel" {
        host("timer.cancel", json!({"id": TIMER}))?;
    } else {
        let minutes = MINUTES
            .into_iter()
            .find(|minutes| minutes.to_string() == action)
            .ok_or_else(|| Error::new("not-found", "unknown action"))?;
        host(
            "timer.set",
            json!({"id": TIMER, "delay_ms": minutes * 60_000}),
        )?;
    }
    tile()
}

fn expired() -> Result<Value, Error> {
    match host("playback.stop", json!({})) {
        Err(error) if error.code != "no-session" => Err(error),
        _ => Ok(Value::Null),
    }
}

fn handle(op: &str, params: &Value) -> Result<Value, Error> {
    match op {
        "widget.render" => tile(),
        "widget.action" => action(params["action"].as_str().unwrap_or_default()),
        "timer.fired" => expired(),
        _ => Err(Error::unsupported()),
    }
}

guest!(handle);
