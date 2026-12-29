//! Scenarios of the host against small WAT guests.
use super::*;
use std::{
    sync::atomic::{AtomicI64, AtomicU64},
    thread,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

/// Profile 2 is a child limited to age 7; unrated content is hidden from it.
const ADULT: i64 = 1;
const CHILD: i64 = 2;

struct App {
    profile: AtomicI64,
    elapsed_ms: AtomicU64,
    start: Instant,
    commands: Mutex<Vec<(String, i64, Option<String>)>>,
}

impl App {
    fn command(&self, name: &str, profile: i64, session: Option<&str>) -> Result<(), HostError> {
        lock(&self.commands).push((name.into(), profile, session.map(Into::into)));
        Ok(())
    }
}

impl Profiles for App {
    fn active(&self) -> i64 {
        self.profile.load(SeqCst)
    }

    fn allows_age(&self, profile: i64, age_rating: Option<u8>) -> bool {
        profile == ADULT || age_rating.is_some_and(|age| age <= 7)
    }
}

impl Library for App {
    fn list(
        &self,
        _profile: i64,
        _query: Option<&str>,
        _offset: u64,
        _limit: u32,
    ) -> Result<Vec<LibraryItem>, HostError> {
        Ok([(1, Some(0)), (2, Some(16)), (3, None)]
            .map(|(id, age_rating)| LibraryItem {
                explicit: None,
                id,
                kind: "film".into(),
                title: format!("Film {id}"),
                year: None,
                age_rating,
            })
            .into())
    }
}

impl Playback for App {
    fn state(&self, profile: i64) -> PlaybackState {
        PlaybackState {
            session: (profile == ADULT).then(|| "s1".into()),
            status: PlaybackStatus::Playing,
            position_ms: 10,
            duration_ms: None,
            title: Some("Secret".into()),
        }
    }

    fn pause(&self, profile: i64, session: Option<&str>) -> Result<(), HostError> {
        self.command("pause", profile, session)
    }

    fn resume(&self, profile: i64, session: Option<&str>) -> Result<(), HostError> {
        self.command("resume", profile, session)
    }

    fn stop(&self, profile: i64, session: Option<&str>) -> Result<(), HostError> {
        self.command("stop", profile, session)
    }
}

impl Clock for App {
    fn now(&self) -> Instant {
        self.start + Duration::from_millis(self.elapsed_ms.load(SeqCst))
    }
}

struct Host {
    runtime: Runtime,
    app: Arc<App>,
    _data: tempfile::TempDir,
}

fn host_with(limits: Limits) -> Host {
    let app = Arc::new(App {
        profile: AtomicI64::new(ADULT),
        elapsed_ms: AtomicU64::new(0),
        start: Instant::now(),
        commands: Mutex::default(),
    });
    let data = tempfile::tempdir().unwrap();
    let runtime = Runtime::new(
        data.path().join("extensions"),
        Application {
            profiles: app.clone(),
            library: app.clone(),
            playback: app.clone(),
            clock: app.clone(),
        },
        limits,
    )
    .unwrap();
    Host {
        runtime,
        app,
        _data: data,
    }
}

fn host() -> Host {
    host_with(Limits::default())
}

const ID: &str = "org.example.test";

/// A guest whose `salokino_call` is `body`, with `data` placed at 1024.
fn module(data: &str, body: &str) -> Vec<u8> {
    let data = data.replace('\\', "\\\\").replace('"', "\\\"");
    wat::parse_str(format!(
        r#"(module
          (import "salokino" "host" (func $host (param i32 i32) (result i64)))
          (memory (export "memory") 2)
          (global $next (mut i32) (i32.const 65536))
          (data (i32.const 1024) "{data}")
          (func (export "salokino_abi_version") (result i32) (i32.const 1))
          (func (export "salokino_alloc") (param $len i32) (result i32) (local $start i32)
            (local.set $start (global.get $next))
            (global.set $next (i32.add (global.get $next) (local.get $len)))
            (block $enough (loop $grow
              (br_if $enough
                (i32.ge_u (i32.mul (memory.size) (i32.const 65536)) (global.get $next)))
              (if (i32.lt_s (memory.grow (i32.const 1)) (i32.const 0)) (then unreachable))
              (br $grow)))
            (local.get $start))
          (func (export "salokino_call") (param $ptr i32) (param $len i32) (result i64) {body}))"#
    ))
    .unwrap()
}

/// Makes each host call in turn and answers with the last response.
fn calling(requests: &[String]) -> Vec<u8> {
    let mut offset = 1024;
    let calls: Vec<_> = requests
        .iter()
        .map(|request| {
            let call = format!(
                "(call $host (i32.const {offset}) (i32.const {}))",
                request.len()
            );
            offset += request.len();
            call
        })
        .collect();
    let (last, first) = calls.split_last().unwrap();
    let first: String = first.iter().map(|call| format!("(drop {call})")).collect();
    module(&requests.concat(), &format!("{first}{last}"))
}

/// Answers every operation with `response`.
fn answering(response: &str) -> Vec<u8> {
    let packed = (1024u64 << 32) | response.len() as u64;
    module(response, &format!("(i64.const {packed})"))
}

fn request(op: &str, params: Value) -> String {
    json!({"op": op, "params": params}).to_string()
}

fn manifest(kind: &str, permissions: &[&str]) -> Manifest {
    Manifest::parse(
        json!({
            "id": ID, "name": "Test", "version": "1.0.0", "author": "Test",
            "description": "Test", "type": kind, "permissions": permissions, "entry": "a.wasm",
        })
        .to_string()
        .as_bytes(),
    )
    .unwrap()
}

fn extension(manifest: Manifest, module: Vec<u8>) -> Extension {
    Extension {
        granted: manifest.permissions.iter().cloned().collect(),
        manifest,
        module,
        settings: Map::new(),
        consecutive_failures: 0,
    }
}

impl Host {
    fn load(&self, kind: &str, permissions: &[&str], module: Vec<u8>) {
        self.runtime
            .load(extension(manifest(kind, permissions), module))
            .unwrap();
    }

    /// The guest's raw response, without the schema of an operation.
    fn raw(&self) -> Value {
        let extension = self.runtime.get(ID).unwrap();
        self.runtime
            .engine
            .run(
                &self.runtime.shared,
                &extension,
                self.runtime.active(),
                &json!({"op": "lifecycle.enable", "params": {}}),
            )
            .unwrap()
    }

    fn host_call(&self, permissions: &[&str], op: &str, params: Value) -> Value {
        self.load("service", permissions, calling(&[request(op, params)]));
        self.raw()
    }
}

fn code(response: &Value) -> &str {
    response["error"]["code"].as_str().unwrap_or("none")
}

fn failure(result: Result<(), CallError>) -> (Failure, bool) {
    match result {
        Err(CallError::Failed { failure, disabled }) => (failure, disabled),
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[test]
fn undeclared_access_is_refused() {
    let host = host();
    for (op, params) in [
        ("storage.get", json!({"key": "a"})),
        ("storage.set", json!({"key": "a", "value": "b"})),
        ("storage.remove", json!({"key": "a"})),
        ("library.list", json!({})),
        ("playback.state", json!({})),
        ("playback.pause", json!({})),
        ("playback.stop", json!({})),
        ("http.get", json!({"url": "https://example.org/"})),
    ] {
        let response = host.host_call(&[], op, params);
        assert_eq!(code(&response), "permission-denied", "{op}: {response}");
    }
    assert!(lock(&host.app.commands).is_empty());
    assert_eq!(
        code(&host.host_call(&[], "file.read", json!({}))),
        "unsupported"
    );
    assert_eq!(
        code(&host.host_call(&[], "timer.set", json!({"id": "a", "delay_ms": 1}))),
        "invalid-request"
    );
}

#[test]
fn grants_beyond_the_manifest_and_unaccepted_permissions_do_nothing() {
    let host = host();
    let module = calling(&[request("playback.stop", json!({}))]);
    let mut undeclared = extension(manifest("service", &[]), module.clone());
    undeclared.granted.insert(Permission::PlaybackControl);
    host.runtime.load(undeclared).unwrap();
    assert_eq!(code(&host.raw()), "permission-denied");

    let mut declined = extension(manifest("service", &["playback.control"]), module);
    declined.granted.clear();
    host.runtime.load(declined).unwrap();
    assert_eq!(code(&host.raw()), "permission-denied");
}

#[test]
fn playback_and_library_follow_the_acting_profile() {
    let host = host();
    let response = host.host_call(&["playback.control"], "playback.state", json!({}));
    assert_eq!(response["ok"]["session"], "s1");
    assert_eq!(response["ok"].get("title"), None, "needs playback.events");
    let response = host.host_call(&["playback.events"], "playback.state", json!({}));
    assert_eq!(response["ok"]["title"], "Secret");

    host.app.profile.store(CHILD, SeqCst);
    host.host_call(
        &["playback.control"],
        "playback.stop",
        json!({"session": "s1"}),
    );
    assert_eq!(
        *lock(&host.app.commands),
        [("stop".into(), CHILD, Some("s1".into()))]
    );
    let response = host.host_call(&["library.read"], "library.list", json!({}));
    assert_eq!(response["ok"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(response["ok"]["items"][0]["id"], 1);
}

#[test]
fn storage_is_per_profile_and_bounded() {
    let host = host_with(Limits {
        storage_bytes: 100,
        ..Limits::default()
    });
    let set = |value: &str| {
        host.host_call(
            &["storage"],
            "storage.set",
            json!({"key": "k", "value": value}),
        )
    };
    let get = || host.host_call(&["storage"], "storage.get", json!({"key": "k"}));
    assert_eq!(set("small"), json!({"ok": null}));
    assert_eq!(code(&set(&"x".repeat(100))), "limit-exceeded");
    assert_eq!(get()["ok"]["value"], "small");

    host.app.profile.store(CHILD, SeqCst);
    assert_eq!(get()["ok"]["value"], Value::Null);
    assert_eq!(
        code(&set(&"x".repeat(95))),
        "limit-exceeded",
        "quota is shared"
    );

    host.app.profile.store(ADULT, SeqCst);
    host.runtime.remove_data(ID).unwrap();
    assert_eq!(get()["ok"]["value"], Value::Null);
}

#[test]
fn an_endless_call_is_stopped() {
    let host = host_with(Limits {
        call_time: Duration::from_millis(200),
        ..Limits::default()
    });
    for body in [
        "(loop $again (br $again)) (unreachable)",
        // Time spent in host calls counts too.
        "(loop $again (drop (call $host (i32.const 1024) (i32.const 2))) (br $again)) (unreachable)",
    ] {
        host.load("service", &[], module("{}", body));
        let started = Instant::now();
        let (failure, _) = failure(host.runtime.enabled(ID));
        // Unbounded allocation by the host's replies may hit memory first.
        assert!(
            matches!(failure, Failure::Timeout | Failure::Memory),
            "{failure:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}

#[test]
fn excessive_memory_is_refused() {
    let host = host();
    host.load(
        "service",
        &[],
        module(
            "",
            "(if (i32.lt_s (memory.grow (i32.const 1024)) (i32.const 0)) (then unreachable))
             (i64.const 0)",
        ),
    );
    assert_eq!(failure(host.runtime.enabled(ID)).0, Failure::Memory);

    let oversized = wat::parse_str(
        r#"(module (memory (export "memory") 1025)
          (func (export "salokino_abi_version") (result i32) (i32.const 1))
          (func (export "salokino_alloc") (param i32) (result i32) (i32.const 0))
          (func (export "salokino_call") (param i32 i32) (result i64) (i64.const 0)))"#,
    )
    .unwrap();
    let error = host
        .runtime
        .load(extension(manifest("service", &[]), oversized));
    assert!(error.is_err(), "{error:?}");
}

#[test]
fn incompatible_modules_are_refused_and_the_loaded_version_stays() {
    let host = host();
    host.load("service", &[], answering(r#"{"ok":null}"#));
    let wasi = r#"(module (import "wasi_snapshot_preview1" "fd_write"
        (func (param i32 i32 i32 i32) (result i32))))"#;
    let version_2 = r#"(module (memory (export "memory") 1)
        (func (export "salokino_abi_version") (result i32) (i32.const 2)))"#;
    let endless = r#"(module (memory (export "memory") 1)
        (func $start (loop $again (br $again))) (start $start))"#;
    for module in [
        b"not wasm".to_vec(),
        wat::parse_str(wasi).unwrap(),
        wat::parse_str(version_2).unwrap(),
        wat::parse_str(endless).unwrap(),
        wat::parse_str("(module)").unwrap(),
    ] {
        let replacement = extension(manifest("service", &[]), module);
        assert!(host.runtime.load(replacement).is_err());
    }
    host.runtime.enabled(ID).unwrap();
}

#[test]
fn responses_outside_the_contract_fail() {
    let host = host();
    for response in [
        "not json",
        r#"{"ok":1}"#,
        r#"{"ok":null,"extra":1}"#,
        r#"{"error":{"code":"other","message":""}}"#,
    ] {
        host.load("service", &[], answering(response));
        let (failure, _) = failure(host.runtime.enabled(ID));
        assert!(
            matches!(failure, Failure::Abi(_)),
            "{response}: {failure:?}"
        );
    }
    host.load("service", &[], module("", "(i64.const -1)"));
    assert!(matches!(
        failure(host.runtime.enabled(ID)).0,
        Failure::Abi(_)
    ));
}

#[test]
fn repeated_failures_disable_the_extension() {
    let host = host();
    // Traps on operations starting with "timer"; otherwise sets a timer.
    let timer = request("timer.set", json!({"id": "a", "delay_ms": 1000}));
    let body = format!(
        "(if (i32.eq (i32.load8_u (i32.add (local.get $ptr) (i32.const 7))) (i32.const {t}))
           (then unreachable))
         (call $host (i32.const 1024) (i32.const {len}))",
        t = b't',
        len = timer.len()
    );
    host.load("service", &[], module(&timer, &body));
    let fire = || {
        host.app.elapsed_ms.fetch_add(2000, SeqCst);
        let mut results = host.runtime.fire_due_timers();
        failure(results.remove(0).1)
    };
    for _ in 0..2 {
        host.runtime.enabled(ID).unwrap();
        let (failure, disabled) = fire();
        assert!(matches!(failure, Failure::Trap(_)), "{failure:?}");
        assert!(!disabled);
        assert_eq!(host.runtime.consecutive_failures(ID), Some(1));
    }
    // A success resets the count, so three in a row are needed.
    host.load("service", &[], module("", "unreachable"));
    assert!(!failure(host.runtime.enabled(ID)).1);
    assert!(!failure(host.runtime.enabled(ID)).1);
    assert!(failure(host.runtime.enabled(ID)).1);
    assert_eq!(host.runtime.enabled(ID), Err(CallError::Disabled));

    // The state survives a reload by the application, until it resets the count.
    let mut stored = extension(manifest("service", &[]), answering(r#"{"ok":null}"#));
    stored.consecutive_failures = 3;
    host.runtime.load(stored).unwrap();
    assert_eq!(host.runtime.enabled(ID), Err(CallError::Disabled));
    host.load("service", &[], answering(r#"{"ok":null}"#));
    host.runtime.enabled(ID).unwrap();
}

#[test]
fn guest_errors_do_not_count_as_failures() {
    let host = host();
    host.load(
        "service",
        &[],
        answering(r#"{"error":{"code":"unavailable","message":"provider down"}}"#),
    );
    for _ in 0..5 {
        assert_eq!(
            host.runtime.enabled(ID),
            Err(HostError::new(ErrorCode::Unavailable, "provider down").into())
        );
    }
    assert_eq!(host.runtime.consecutive_failures(ID), Some(0));
    host.load(
        "service",
        &[],
        answering(r#"{"error":{"code":"unsupported","message":""}}"#),
    );
    host.runtime.enabled(ID).unwrap();
}

#[test]
fn unloading_cancels_a_running_call() {
    let host = host();
    host.load(
        "service",
        &[],
        module("", "(loop $again (br $again)) (unreachable)"),
    );
    thread::scope(|scope| {
        let call = scope.spawn(|| host.runtime.enabled(ID));
        thread::sleep(Duration::from_millis(200));
        host.runtime.unload(ID);
        assert_eq!(call.join().unwrap(), Err(CallError::Cancelled));
    });
    assert_eq!(host.runtime.enabled(ID), Err(CallError::NotLoaded));
}

#[test]
fn timers_fire_once_and_never_outlive_their_owner() {
    let host = host();
    let set = request("timer.set", json!({"id": "a", "delay_ms": 60000}));
    let stop = request("playback.stop", json!({}));
    let body = format!(
        "(if (result i64)
           (i32.eq (i32.load8_u (i32.add (local.get $ptr) (i32.const 7))) (i32.const {t}))
           (then (drop (call $host (i32.const {stop_at}) (i32.const {stop_len}))) (i64.const {ok}))
           (else (drop (call $host (i32.const 1024) (i32.const {set_len}))) (i64.const {ok})))",
        t = b't',
        set_len = set.len(),
        stop_at = 1024 + set.len(),
        stop_len = stop.len(),
        ok = (u64::from(1024 + (set.len() + stop.len()) as u32) << 32) | 11,
    );
    let data = format!("{set}{stop}{{\"ok\":null}}");
    let load = || host.load("service", &["playback.control"], module(&data, &body));
    let advance = |ms| {
        host.app.elapsed_ms.fetch_add(ms, SeqCst);
        host.runtime.fire_due_timers()
    };

    load();
    host.runtime.enabled(ID).unwrap();
    assert!(advance(59_000).is_empty());
    assert_eq!(advance(1_000), [(ID.to_owned(), Ok(()))]);
    assert!(advance(60_000).is_empty(), "fires once");
    assert_eq!(*lock(&host.app.commands), [("stop".into(), ADULT, None)]);

    // Unload, reload (update), profile selection, and a forgotten notification.
    host.runtime.enabled(ID).unwrap();
    host.runtime.unload(ID);
    load();
    assert!(advance(120_000).is_empty());
    host.runtime.enabled(ID).unwrap();
    load();
    assert!(advance(120_000).is_empty());
    host.runtime.enabled(ID).unwrap();
    host.runtime.profile_left(ADULT);
    assert!(advance(120_000).is_empty());
    host.runtime.enabled(ID).unwrap();
    host.app.profile.store(CHILD, SeqCst);
    assert!(advance(120_000).is_empty());
    assert_eq!(lock(&host.app.commands).len(), 1);
}

#[test]
fn timers_report_remaining_time_and_are_limited() {
    let host = host_with(Limits {
        timers: 1,
        ..Limits::default()
    });
    let set = |id: &str| request("timer.set", json!({"id": id, "delay_ms": 5000}));
    let run = |requests: &[String]| {
        host.load("service", &[], calling(requests));
        host.raw()
    };
    let response = run(&[set("a"), request("timer.get", json!({"id": "a"}))]);
    assert_eq!(response["ok"]["remaining_ms"], 5000);
    let response = run(&[set("a"), set("a")]);
    assert_eq!(response, json!({"ok": null}), "replacing is not adding");
    assert_eq!(code(&run(&[set("a"), set("b")])), "limit-exceeded");
    let response = run(&[
        set("a"),
        request("timer.cancel", json!({"id": "a"})),
        request("timer.get", json!({"id": "a"})),
    ]);
    assert_eq!(response["ok"]["remaining_ms"], Value::Null);
}

#[test]
fn operations_need_the_matching_type_or_permission() {
    let host = host();
    let tile = r#"{"ok":{"title":"T","body":{"kind":"text","text":"x"}}}"#;
    let denied = |result: Result<Tile, CallError>| matches!(result, Err(CallError::Error(e)) if e.code == ErrorCode::PermissionDenied);
    host.load("widget", &[], answering(tile));
    assert!(denied(host.runtime.widget_render(ID)));
    assert!(denied(host.runtime.widget_action(ID, "a")));
    assert!(host.runtime.source_list(ID, None, None).is_err());
    assert!(host.runtime.metadata_series(ID, "x", None).is_err());
    host.load("widget", &["ui.home-widget"], answering(tile));
    assert_eq!(host.runtime.widget_render(ID).unwrap().title, "T");

    let event = PlaybackEvent {
        event: PlaybackEventKind::Ended,
        session: "s1".into(),
        title: None,
    };
    // Would fail if delivered.
    host.load("service", &[], module("", "unreachable"));
    assert!(host.runtime.playback_event(ADULT, &event).is_empty());
    host.load("service", &["playback.events"], module("", "unreachable"));
    assert_eq!(host.runtime.playback_event(ADULT, &event).len(), 1);
}

#[test]
fn source_items_above_the_profile_age_are_hidden() {
    let host = host();
    let page = r#"{"ok":{"items":[{"id":"a","title":"A","age_rating":0},{"id":"b","title":"B"}]}}"#;
    host.load("content-source", &[], answering(page));
    assert_eq!(
        host.runtime
            .source_list(ID, None, None)
            .unwrap()
            .items
            .len(),
        2
    );
    host.app.profile.store(CHILD, SeqCst);
    let items = host.runtime.source_list(ID, Some("q"), None).unwrap().items;
    assert_eq!(items.len(), 1);

    let link = r#"{"ok":{"title":"B","url":"https://example.org/b","attribution":{"text":"x"}}}"#;
    host.load("content-source", &["network:example.org"], answering(link));
    assert_eq!(
        host.runtime.source_resolve(ID, "b"),
        Err(HostError::denied("not allowed for this profile").into())
    );
}

/// A mock server standing in for `name`.
async fn mock(host: &Host, name: &str) -> MockServer {
    let server = MockServer::start().await;
    host.runtime.route_for_tests(name, *server.address());
    server
}

async fn serve(server: &MockServer, at: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(at))
        .respond_with(response)
        .mount(server)
        .await;
}

fn redirect(to: &str) -> ResponseTemplate {
    ResponseTemplate::new(302).insert_header("location", to)
}

#[tokio::test(flavor = "multi_thread")]
async fn redirects_are_checked_like_the_first_request() {
    let host = host();
    let server = mock(&host, "example.org").await;
    let mirror = mock(&host, "a.example.net").await;
    serve(&server, "/granted", redirect("https://a.example.net/file")).await;
    serve(
        &mirror,
        "/file",
        ResponseTemplate::new(200).set_body_string("data"),
    )
    .await;
    serve(&server, "/other", redirect("https://evil.test/")).await;
    serve(&server, "/loopback", redirect("https://127.0.0.1/")).await;
    serve(&server, "/plain", redirect("http://example.org/granted")).await;
    serve(&server, "/local", redirect("https://localhost/")).await;
    serve(&server, "/again", redirect("/again")).await;
    let permissions = [
        "network:example.org",
        "network:*.example.net",
        "network:localhost",
    ];
    let get = |at: &str| {
        let url = format!("https://example.org{at}");
        host.host_call(&permissions, "http.get", json!({"url": url}))
    };
    let response = get("/granted");
    assert_eq!(response["ok"]["body"], "data", "{response}");
    assert_eq!(response["ok"]["url"], "https://a.example.net/file");
    assert_eq!(code(&get("/other")), "permission-denied");
    for at in ["/loopback", "/plain", "/local", "/again"] {
        let response = get(at);
        assert_eq!(code(&response), "network", "{at}: {response}");
    }
    assert_eq!(server.received_requests().await.unwrap().len(), 11);
}

#[test]
fn names_resolving_to_private_addresses_are_unreachable() {
    let host = host();
    let response = host.host_call(
        &["network:localhost"],
        "http.get",
        json!({"url": "https://localhost/"}),
    );
    assert_eq!(code(&response), "network");
    let message = response["error"]["message"].as_str().unwrap();
    assert!(message.contains("no public address"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn media_artwork_and_bodies_follow_the_grants() {
    let host = host_with(Limits {
        message_bytes: 4096,
        ..Limits::default()
    });
    let server = mock(&host, "example.org").await;
    serve(&server, "/film", redirect("/file")).await;
    serve(
        &server,
        "/file",
        ResponseTemplate::new(206).set_body_string("x"),
    )
    .await;
    serve(
        &server,
        "/big",
        ResponseTemplate::new(200).set_body_string("x".repeat(5000)),
    )
    .await;
    let link =
        r#"{"ok":{"title":"F","url":"https://example.org/film","attribution":{"text":"x"}}}"#;
    host.load("content-source", &["network:example.org"], answering(link));
    assert_eq!(
        host.runtime.source_resolve(ID, "f").unwrap().url,
        "https://example.org/file"
    );
    assert_eq!(
        host.runtime.fetch_artwork(ID, "https://example.org/film"),
        Err(HostError::new(ErrorCode::Unavailable, "artwork not available").into())
    );
    assert!(
        host.runtime
            .fetch_artwork(ID, "https://example.net/a")
            .is_err()
    );
    let response = host.host_call(
        &["network:example.org"],
        "http.get",
        json!({"url": "https://example.org/big"}),
    );
    assert_eq!(code(&response), "limit-exceeded");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slow_provider_is_reported_without_failing_the_guest() {
    let host = host_with(Limits {
        call_time: Duration::from_millis(1000),
        ..Limits::default()
    });
    let server = mock(&host, "example.org").await;
    serve(
        &server,
        "/slow",
        ResponseTemplate::new(200).set_delay(Duration::from_secs(30)),
    )
    .await;
    let response = host.host_call(
        &["network:example.org"],
        "http.get",
        json!({"url": "https://example.org/slow"}),
    );
    assert_eq!(code(&response), "network", "{response}");
}

#[test]
fn settings_are_validated_and_defaulted() {
    let mut base = json!({
        "id": ID, "name": "T", "version": "1.0.0", "author": "a", "description": "d",
        "type": "widget", "permissions": [], "entry": "a.wasm",
        "settings": [{"key": "minutes", "label": "Minutes", "type": "choice",
                      "choices": ["15", "30"], "default": "30"}],
    });
    let manifest = Manifest::parse(base.to_string().as_bytes()).unwrap();
    let values = |v: Value| v.as_object().unwrap().clone();
    assert_eq!(
        manifest.resolve_settings(&Map::new()).unwrap()["minutes"],
        "30"
    );
    assert!(
        manifest
            .resolve_settings(&values(json!({"minutes": "15"})))
            .is_ok()
    );
    assert!(
        manifest
            .resolve_settings(&values(json!({"minutes": "20"})))
            .is_err()
    );
    assert!(
        manifest
            .resolve_settings(&values(json!({"other": true})))
            .is_err()
    );
    base["settings"][0]["default"] = json!("45");
    assert!(Manifest::parse(base.to_string().as_bytes()).is_err());
}
