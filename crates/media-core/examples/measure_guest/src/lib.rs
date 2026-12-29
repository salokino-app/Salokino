//! The guest of the Rust example in `docs/architecture/extension-api.md`, plus
//! one operation that parses a large HTTP body.
use serde_json::{Value, json};

#[link(wasm_import_module = "salokino")]
unsafe extern "C" {
    fn host(ptr: *const u8, len: usize) -> u64;
}

#[unsafe(no_mangle)]
pub extern "C" fn salokino_abi_version() -> i32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn salokino_alloc(len: usize) -> *mut u8 {
    // Never freed: the whole instance is discarded after the call.
    Box::leak(vec![0; len].into_boxed_slice()).as_mut_ptr()
}

/// Returns the host's `{"ok": ...}` or `{"error": ...}`.
fn call_host(op: &str, params: Value) -> Value {
    let request = json!({"op": op, "params": params}).to_string();
    unsafe {
        let packed = host(request.as_ptr(), request.len());
        let response = std::slice::from_raw_parts(
            (packed >> 32) as usize as *const u8,
            packed as u32 as usize,
        );
        serde_json::from_slice(response).unwrap()
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn salokino_call(ptr: *const u8, len: usize) -> u64 {
    let request: Value =
        serde_json::from_slice(unsafe { std::slice::from_raw_parts(ptr, len) }).unwrap();
    let response = match request["op"].as_str() {
        Some("widget.render") => {
            let state = call_host("playback.state", json!({}));
            let status = state["ok"]["status"].as_str().unwrap_or("unknown");
            json!({"ok": {"title": "Player", "body": {"kind": "text", "text": status}}})
        }
        // Parses a provider response the way a metadata provider does.
        Some("metadata.series") => {
            let url = "https://api.tvmaze.com/measure";
            let reply = call_host("http.get", json!({"url": url}));
            let show: Value =
                serde_json::from_str(reply["ok"]["body"].as_str().unwrap()).unwrap();
            json!({"ok": {
                "provider_id": "1", "title": "Measured", "episodes": show["episodes"],
                "attribution": {"text": "synthetic"},
            }})
        }
        _ => json!({"error": {"code": "unsupported", "message": "unknown operation"}}),
    };
    let bytes = response.to_string().into_bytes().leak();
    (bytes.as_ptr() as u64) << 32 | bytes.len() as u64
}
