//! A tile that counts something: settings, storage and a widget, in the
//! smallest form. Every call runs in a new instance, so the count lives in the
//! host's storage, one for each profile.
use salokino_guest::{Error, Value, guest, host, json};

const KEY: &str = "count";

/// The host, as a parameter so that the tests can stand in for it.
type Host<'a> = &'a dyn Fn(&str, Value) -> Result<Value, Error>;

fn count(host: Host) -> Result<u64, Error> {
    let stored = host("storage.get", json!({"key": KEY}))?;
    // Absent until the first addition.
    Ok(stored["value"]
        .as_str()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0))
}

fn tile(host: Host) -> Result<Value, Error> {
    let settings = host("settings.get", json!({}))?;
    Ok(json!({
        "title": "Tally",
        "body": {
            "kind": "value",
            "label": settings["label"],
            "value": count(host)?.to_string(),
        },
        "actions": [
            {"id": "add", "label": "Add to the tally"},
            {"id": "reset", "label": "Reset the tally"},
        ],
    }))
}

fn action(action: &str, host: Host) -> Result<Value, Error> {
    match action {
        "add" => {
            let settings = host("settings.get", json!({}))?;
            let step: u64 = settings["step"]
                .as_str()
                .and_then(|step| step.parse().ok())
                .unwrap_or(1);
            let next = count(host)?.saturating_add(step).to_string();
            host("storage.set", json!({"key": KEY, "value": next}))?;
        }
        "reset" => {
            host("storage.remove", json!({"key": KEY}))?;
        }
        _ => return Err(Error::new("not-found", "unknown action")),
    }
    tile(host)
}

pub fn handle(op: &str, params: &Value, host: Host) -> Result<Value, Error> {
    match op {
        "widget.render" => tile(host),
        "widget.action" => action(params["action"].as_str().unwrap_or_default(), host),
        // The lifecycle operations are optional: `unsupported` is accepted too.
        _ => Err(Error::unsupported()),
    }
}

fn entry(op: &str, params: &Value) -> Result<Value, Error> {
    handle(op, params, &host)
}

guest!(entry);
