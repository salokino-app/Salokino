//! The extension contract in `extensions/api/` and its examples must agree.
use serde_json::{Value, json};

const MANIFEST: &str = include_str!("../../../extensions/api/manifest.schema.json");
const MESSAGES: &str = include_str!("../../../extensions/api/messages.schema.json");
const MANIFESTS: &str = include_str!("../../../extensions/api/examples/manifests.json");
const GUEST: &str = include_str!("../../../extensions/api/examples/guest-calls.json");
const HOST: &str = include_str!("../../../extensions/api/examples/host-calls.json");

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// Whether `instance` matches one definition of the message schema.
fn matches(definition: &str, instance: &Value) -> bool {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$ref": format!("#/$defs/{definition}"),
        "$defs": parse(MESSAGES)["$defs"],
    });
    jsonschema::validator_for(&schema)
        .unwrap()
        .is_valid(instance)
}

#[test]
fn example_manifests_are_valid() {
    let validator = jsonschema::validator_for(&parse(MANIFEST)).unwrap();
    for manifest in parse(MANIFESTS).as_array().unwrap() {
        assert!(validator.is_valid(manifest), "{manifest}");
    }
}

#[test]
fn manifest_rejects_unknown_permissions_and_broad_wildcards() {
    let validator = jsonschema::validator_for(&parse(MANIFEST)).unwrap();
    for permission in [
        "library.write",
        "network:*",
        "network:*.org",
        "network:a.*.org",
        "network:127.0.0.1",
        "network:*.0.1",
        "network:Example.org",
    ] {
        let mut manifest = parse(MANIFESTS)[0].clone();
        manifest["permissions"] = json!([permission]);
        assert!(!validator.is_valid(&manifest), "{permission}");
    }
}

#[test]
fn every_operation_has_a_valid_example() {
    let defs = parse(MESSAGES)["$defs"].clone();
    for (side, examples) in [("guest", GUEST), ("host", HOST)] {
        let examples = parse(examples);
        let mut seen = Vec::new();
        for example in examples.as_array().unwrap() {
            let (request, response) = (&example["request"], &example["response"]);
            let op = request["op"].as_str().unwrap();
            assert!(matches(&format!("{side}Request"), request), "{request}");
            match response.get("ok") {
                Some(result) => assert!(
                    matches(&format!("{side}.{op}.result"), result),
                    "{op}: {result}"
                ),
                None => assert!(matches("errorResponse", response), "{op}: {response}"),
            }
            seen.push(format!("{side}.{op}.params"));
        }
        for name in defs.as_object().unwrap().keys() {
            if name.starts_with(&format!("{side}.")) && name.ends_with(".params") {
                assert!(seen.contains(name), "no example for {name}");
            }
        }
    }
}

#[test]
fn malformed_messages_are_rejected() {
    let call = |op: &str, params: Value| json!({"op": op, "params": params});
    assert!(!matches(
        "hostRequest",
        &call("http.get", json!({"url": "http://a.b/"}))
    ));
    assert!(!matches(
        "hostRequest",
        &call("file.read", json!({"path": "/"}))
    ));
    assert!(!matches(
        "hostRequest",
        &call("timer.set", json!({"id": "a", "delay_ms": 1}))
    ));
    assert!(!matches(
        "guest.widget.render.result",
        &json!({"title": "x", "body": {"kind": "html", "html": "<b>"}})
    ));
}
