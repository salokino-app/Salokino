//! Measures the limits of ADR-018 with a real Rust guest.
//!
//! ```sh
//! (cd crates/media-core/examples/measure_guest &&
//!     cargo build --release --target wasm32-unknown-unknown)
//! cargo run --release -p media-core --features test-support \
//!     --example measure_extensions -- \
//!     crates/media-core/examples/measure_guest/target/wasm32-unknown-unknown/release/measure_guest.wasm
//! ```
use media_core::extensions::*;
use serde_json::{Map, json};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

struct App;

impl Profiles for App {
    fn active(&self) -> i64 {
        1
    }
    fn allows_age(&self, _: i64, _: Option<u8>) -> bool {
        true
    }
}

impl Library for App {
    fn list(&self, _: i64, _: Option<&str>, _: u64, _: u32) -> Result<Vec<LibraryItem>, HostError> {
        Ok(Vec::new())
    }
}

impl Playback for App {
    fn state(&self, _: i64) -> PlaybackState {
        PlaybackState {
            session: None,
            status: PlaybackStatus::Idle,
            position_ms: 0,
            duration_ms: None,
            title: None,
        }
    }
    fn pause(&self, _: i64, _: Option<&str>) -> Result<(), HostError> {
        Ok(())
    }
    fn resume(&self, _: i64, _: Option<&str>) -> Result<(), HostError> {
        Ok(())
    }
    fn stop(&self, _: i64, _: Option<&str>) -> Result<(), HostError> {
        Ok(())
    }
}

/// A local server answering every request with the current body.
fn serve(body: Arc<Mutex<String>>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            let body = body.lock().unwrap();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    address
}

fn extension(module: &[u8], id: &str, kind: &str, permissions: &[&str]) -> Extension {
    let manifest = json!({
        "id": id, "name": id, "version": "1.0.0", "author": "a", "description": "d",
        "type": kind, "permissions": permissions, "entry": "a.wasm",
    });
    let manifest = Manifest::parse(manifest.to_string().as_bytes()).unwrap();
    Extension {
        granted: manifest.permissions.iter().cloned().collect(),
        manifest,
        module: module.to_vec(),
        settings: Map::new(),
        consecutive_failures: 0,
    }
}

fn runtime(body: &Arc<Mutex<String>>, address: SocketAddr, limits: Limits) -> Runtime {
    let data = std::env::temp_dir().join(format!("measure-extensions-{}", std::process::id()));
    let app = Arc::new(App);
    let application = Application {
        profiles: app.clone(),
        library: app.clone(),
        playback: app,
        clock: Arc::new(SystemClock),
    };
    let runtime = Runtime::new(data, application, limits).unwrap();
    runtime.route_for_tests("api.tvmaze.com", address);
    body.lock().unwrap().clear();
    runtime
}

fn percentile(mut samples: Vec<Duration>, percent: usize) -> Duration {
    samples.sort();
    samples[(samples.len() - 1) * percent / 100]
}

/// A TVmaze-like show with `count` episodes of about 600 bytes.
fn episodes(count: usize) -> String {
    let summary = "A sentence about the episode. ".repeat(17);
    let episodes: Vec<_> = (0..count)
        .map(|n| json!({"season": 1, "episode": n, "title": "Episode", "summary": summary}))
        .collect();
    json!({"episodes": episodes}).to_string()
}

/// A WAT guest with `data` at 1024 and `body` as its `salokino_call`.
fn wat_guest(data: &str, body: &str) -> Vec<u8> {
    let data = data.replace('"', "\\\"");
    wat::parse_str(format!(
        r#"(module
          (import "salokino" "host" (func $host (param i32 i32) (result i64)))
          (memory (export "memory") 256)
          (data (i32.const 1024) "{data}")
          (func (export "salokino_abi_version") (result i32) (i32.const 1))
          (func (export "salokino_alloc") (param i32) (result i32) (i32.const 12582912))
          (func (export "salokino_call") (param i32 i32) (result i64) {body}))"#
    ))
    .unwrap()
}

/// How long an endless call runs, and the cost of one storage write near the quota.
fn time_and_storage(body: &Arc<Mutex<String>>, address: SocketAddr) {
    let host = runtime(body, address, Limits::default());
    let endless = wat_guest("", "(loop $again (br $again)) (unreachable)");
    host.load(extension(&endless, "org.example.endless", "service", &[]))
        .unwrap();
    let started = Instant::now();
    assert!(host.enabled("org.example.endless").is_err());
    println!("endless call stopped after {:?}", started.elapsed());

    for megabytes in [1, 7] {
        let request = json!({"op": "storage.set", "params": {
            "key": "k", "value": "x".repeat(megabytes << 20),
        }})
        .to_string();
        let response = r#"{"ok":null}"#;
        let call = format!(
            "(drop (call $host (i32.const 1024) (i32.const {}))) (i64.const {})",
            request.len(),
            ((1024 + request.len() as u64) << 32) | response.len() as u64
        );
        let guest = wat_guest(&format!("{request}{response}"), &call);
        let id = "org.example.storage";
        host.load(extension(&guest, id, "service", &["storage"]))
            .unwrap();
        let writes = (0..10)
            .map(|_| {
                let started = Instant::now();
                host.enabled(id).unwrap();
                started.elapsed()
            })
            .collect();
        println!(
            "storage.set of {megabytes} MiB: median {:?}",
            percentile(writes, 50)
        );
        host.remove_data(id).unwrap();
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("path to measure_guest.wasm");
    let module = std::fs::read(path).unwrap();
    let body = Arc::new(Mutex::new(String::new()));
    let address = serve(body.clone());
    let widget = || extension(&module, "org.example.widget", "widget", &["ui.home-widget"]);
    let provider = || {
        extension(
            &module,
            "org.example.provider",
            "information-provider",
            &["network:api.tvmaze.com"],
        )
    };

    let host = runtime(&body, address, Limits::default());
    println!("guest module: {} bytes", module.len());
    let loads = (0..10)
        .map(|_| {
            let started = Instant::now();
            host.load(widget()).unwrap();
            started.elapsed()
        })
        .collect();
    println!(
        "load (compile and check): median {:?}",
        percentile(loads, 50)
    );
    let calls: Vec<_> = (0..1000)
        .map(|_| {
            let started = Instant::now();
            host.widget_render("org.example.widget").unwrap();
            started.elapsed()
        })
        .collect();
    println!(
        "call with one host call: median {:?}, p99 {:?}",
        percentile(calls.clone(), 50),
        percentile(calls, 99)
    );

    for count in [200, 2000, 10000] {
        let show = episodes(count);
        let size = show.len();
        // The smallest memory limit, to 1 MiB, with which the call succeeds.
        let (mut low, mut high) = (1, 512);
        let mut time = Duration::ZERO;
        while low < high {
            let middle = (low + high) / 2;
            let limits = Limits {
                memory_bytes: middle << 20,
                call_time: Duration::from_secs(60),
                message_bytes: 32 << 20,
                ..Limits::default()
            };
            let host = runtime(&body, address, limits);
            *body.lock().unwrap() = show.clone();
            let loaded = host.load(provider()).is_ok();
            let started = Instant::now();
            if loaded
                && host
                    .metadata_series("org.example.provider", "x", None)
                    .is_ok()
            {
                time = started.elapsed();
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        println!("{count} episodes, {size} bytes of JSON: {low} MiB of memory, {time:?}");
    }
    time_and_storage(&body, address);
}
