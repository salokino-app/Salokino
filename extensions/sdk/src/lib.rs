//! The guest side of extension ABI version 1
//! (`docs/architecture/extension-api.md`).

pub use serde_json::{self, Value, json};

/// An error response: one of the codes of the API and a developer message.
#[derive(Debug)]
pub struct Error {
    pub code: String,
    pub message: String,
}

impl Error {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn unsupported() -> Self {
        Self::new("unsupported", "unknown operation")
    }
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "salokino")]
unsafe extern "C" {
    #[link_name = "host"]
    fn host_import(ptr: *const u8, len: usize) -> u64;
}

/// Sends one request to the host.
#[cfg(target_arch = "wasm32")]
pub fn host(op: &str, params: Value) -> Result<Value, Error> {
    let request = json!({"op": op, "params": params}).to_string();
    // SAFETY: the host returns a buffer it wrote into our memory, obtained from
    // `salokino_alloc`.
    let mut response: Value = unsafe {
        let packed = host_import(request.as_ptr(), request.len());
        serde_json::from_slice(std::slice::from_raw_parts(
            (packed >> 32) as usize as *const u8,
            packed as u32 as usize,
        ))
    }
    .map_err(|e| Error::new("invalid-request", e.to_string()))?;
    match response.get_mut("ok") {
        Some(result) => Ok(result.take()),
        None => Err(Error::new(
            response["error"]["code"].as_str().unwrap_or("unavailable"),
            response["error"]["message"].as_str().unwrap_or_default(),
        )),
    }
}

/// Only so that the guests also check on the build machine.
#[cfg(not(target_arch = "wasm32"))]
pub fn host(_: &str, _: Value) -> Result<Value, Error> {
    Err(Error::new("unsupported", "there is no host outside wasm"))
}

/// The body of a successful `http.get`; other statuses are errors.
pub fn get_json(url: &str) -> Result<Value, Error> {
    let response = host("http.get", json!({"url": url}))?;
    match response["status"].as_u64() {
        Some(200) => serde_json::from_str(response["body"].as_str().unwrap_or_default())
            .map_err(|_| Error::new("unavailable", "the provider did not answer with JSON")),
        Some(404) => Err(Error::new("not-found", "not found by the provider")),
        _ => Err(Error::new(
            "unavailable",
            "the provider refused the request",
        )),
    }
}

/// Percent-encodes a query value.
pub fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Exports the ABI, answering each request with `handle(op, params)`.
#[macro_export]
macro_rules! guest {
    ($handle:path) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn salokino_abi_version() -> i32 {
            1
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn salokino_alloc(len: usize) -> *mut u8 {
            // Never freed: the whole instance is discarded after the call.
            Box::leak(vec![0; len].into_boxed_slice()).as_mut_ptr()
        }

        /// # Safety
        /// The host passes a buffer it wrote into memory from `salokino_alloc`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn salokino_call(ptr: *const u8, len: usize) -> u64 {
            let request = unsafe { std::slice::from_raw_parts(ptr, len) };
            let response = $crate::respond(request, $handle).leak();
            (response.as_ptr() as u64) << 32 | response.len() as u64
        }
    };
}

/// The response bytes to one request.
pub fn respond(
    request: &[u8],
    handle: impl FnOnce(&str, &Value) -> Result<Value, Error>,
) -> Vec<u8> {
    let request: Value = serde_json::from_slice(request).unwrap_or_default();
    let response = match handle(
        request["op"].as_str().unwrap_or_default(),
        &request["params"],
    ) {
        Ok(result) => json!({"ok": result}),
        Err(e) => {
            let message: String = e.message.chars().take(500).collect();
            json!({"error": {"code": e.code, "message": message}})
        }
    };
    response.to_string().into_bytes()
}
