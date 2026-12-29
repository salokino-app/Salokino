//! Offline tests: the host is a map in memory.
use std::{cell::RefCell, collections::HashMap};

use salokino_guest::{Error, Value, json};
use tally::handle;

fn run(store: &RefCell<HashMap<String, String>>, op: &str, params: Value) -> Result<Value, Error> {
    let host = |op: &str, params: Value| {
        let key = params["key"].as_str().unwrap_or_default().to_owned();
        Ok(match op {
            "settings.get" => json!({"label": "Walks", "step": "5"}),
            "storage.get" => json!({"value": store.borrow().get(&key)}),
            "storage.set" => {
                let value = params["value"].as_str().unwrap_or_default().to_owned();
                store.borrow_mut().insert(key, value);
                Value::Null
            }
            "storage.remove" => {
                store.borrow_mut().remove(&key);
                Value::Null
            }
            _ => return Err(Error::unsupported()),
        })
    };
    handle(op, &params, &host)
}

#[test]
fn counts_by_the_configured_step_and_resets() {
    let store = RefCell::default();
    let shown = |tile: Value| tile["body"]["value"].as_str().unwrap().to_owned();

    let tile = run(&store, "widget.render", json!({})).unwrap();
    assert_eq!(tile["body"]["label"], "Walks");
    assert_eq!(shown(tile), "0");
    run(&store, "widget.action", json!({"action": "add"})).unwrap();
    let tile = run(&store, "widget.action", json!({"action": "add"})).unwrap();
    assert_eq!(shown(tile), "10");
    let tile = run(&store, "widget.action", json!({"action": "reset"})).unwrap();
    assert_eq!(shown(tile), "0");
}

#[test]
fn refuses_what_it_does_not_know() {
    let store = RefCell::default();
    let error = |op, params| run(&store, op, params).unwrap_err().code;
    assert_eq!(
        error("widget.action", json!({"action": "double"})),
        "not-found"
    );
    assert_eq!(error("source.list", json!({})), "unsupported");
}
