//! The delivered extensions, built and packaged as they are shipped, run on the
//! host against a local server. The answers are SYNTHETIC: they follow the
//! providers' public API documentation and were not recorded from the services,
//! which this project's build machines cannot reach.
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

use media_core::extensions::{
    Application, CallError, Clock, ErrorCode, Extension, HostError, Library, LibraryItem, Limits,
    Playback, PlaybackState, PlaybackStatus, Profiles, Runtime, SystemClock, package,
};
use serde_json::{Map, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

/// Profile 2 is a child: it sees rated content only.
struct App;

impl Profiles for App {
    fn active(&self) -> i64 {
        1
    }

    fn allows_age(&self, profile: i64, age_rating: Option<u8>) -> bool {
        profile == 1 || age_rating.is_some()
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

/// The catalogue written by the packaging script, built once per test run.
static CATALOGUE: LazyLock<PathBuf> = LazyLock::new(|| {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("extensions");
    let mut script = Command::new("node");
    script
        .arg(root.join("scripts/package-extensions.mjs"))
        .arg(&output)
        .env("CARGO", env!("CARGO"));
    let status = script.status().expect("node runs the packaging script");
    assert!(
        status.success(),
        "the extensions could not be packaged; is the wasm32-unknown-unknown target installed?"
    );
    output
});

struct Host {
    runtime: Runtime,
    server: MockServer,
    _data: tempfile::TempDir,
}

/// Installs the packaged extension `id` from the catalogue, granting
/// `permissions` (`None` for everything it requests) and routing its hosts to a
/// local server.
async fn install(id: &str, permissions: Option<&[&str]>, hosts: &[&str]) -> Host {
    let server = MockServer::start().await;
    let data = tempfile::tempdir().unwrap();
    let app = Arc::new(App);
    let runtime = load(
        id,
        permissions,
        data.path(),
        Application {
            profiles: app.clone(),
            library: app.clone(),
            playback: app,
            clock: Arc::new(SystemClock),
        },
    );
    for host in hosts {
        runtime.route_for_tests(host, *server.address());
    }
    Host {
        runtime,
        server,
        _data: data,
    }
}

/// A runtime running the packaged extension `id`.
fn load(id: &str, permissions: Option<&[&str]>, data: &Path, application: Application) -> Runtime {
    let index = std::fs::read(CATALOGUE.join("index.json")).unwrap();
    let entry = package::read_catalog(&index)
        .unwrap()
        .into_iter()
        .find(|entry| entry.id == id)
        .expect("listed in the catalogue");
    let zip = std::fs::read(CATALOGUE.join(&entry.file)).unwrap();
    let package = package::read_listed(&zip, &entry).unwrap();
    let granted: HashSet<_> = match permissions {
        Some(names) => names.iter().map(|name| name.parse().unwrap()).collect(),
        None => package.manifest.permissions.iter().cloned().collect(),
    };
    let runtime = Runtime::new(data.to_owned(), application, Limits::default()).unwrap();
    runtime
        .load(Extension {
            manifest: package.manifest,
            module: package.module,
            granted,
            settings: Map::new(),
            consecutive_failures: 0,
        })
        .unwrap();
    runtime
}

async fn answer(server: &MockServer, at: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(at))
        .respond_with(response)
        .mount(server)
        .await;
}

fn error_code<T: std::fmt::Debug>(result: Result<T, CallError>) -> ErrorCode {
    match result {
        Err(CallError::Error(error)) => error.code,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

mod internet_archive {
    use super::*;

    const ID: &str = "org.salokino.internet-archive";
    const HOSTS: [&str; 2] = ["archive.org", "ia800.us.archive.org"];

    fn synthetic_metadata(title: &str, file: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "metadata": {"title": title, "description": "<p>A <b>synthetic</b> description.</p>"},
            "files": [{"name": file, "format": "WebM"}, {"name": "cover.jpg"}],
        }))
    }

    async fn provider(host: &Host) {
        answer(
            &host.server,
            "/metadata/Tears-of-Steel",
            synthetic_metadata("Tears of Steel", "tears_of_steel_1080p.webm"),
        )
        .await;
        answer(
            &host.server,
            "/metadata/Caminandes1LlamaDrama",
            synthetic_metadata("Llama Drama", "01_llama_drama_1080p.mp4"),
        )
        .await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn lists_the_documented_films_and_resolves_their_media() {
        let host = install(ID, None, &HOSTS).await;
        provider(&host).await;
        answer(
            &host.server,
            "/download/Tears-of-Steel/tears_of_steel_1080p.webm",
            ResponseTemplate::new(302).insert_header(
                "location",
                "https://ia800.us.archive.org/0/items/Tears-of-Steel/film.webm",
            ),
        )
        .await;
        answer(
            &host.server,
            "/0/items/Tears-of-Steel/film.webm",
            ResponseTemplate::new(200),
        )
        .await;

        let page = host.runtime.source_list(ID, None, None).unwrap();
        let titles: Vec<_> = page.items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["Tears of Steel", "Caminandes: Llama Drama"]);
        let description = page.items[0].description.as_deref().unwrap();
        assert!(
            description.starts_with("Licence: CC BY 3.0."),
            "{description}"
        );
        assert!(
            description.ends_with("A synthetic description."),
            "{description}"
        );
        let found = host.runtime.source_list(ID, Some("llama"), None).unwrap();
        assert_eq!(found.items.len(), 1);

        let link = host.runtime.source_resolve(ID, "Tears-of-Steel").unwrap();
        assert_eq!(
            link.url,
            "https://ia800.us.archive.org/0/items/Tears-of-Steel/film.webm"
        );
        assert!(link.attribution.text.contains("Blender Foundation"));
        assert_eq!(link.age_rating, None);
        assert_eq!(
            error_code(host.runtime.source_resolve(ID, "night_of_the_living_dead")),
            ErrorCode::NotFound
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_redirect_without_the_subdomain_grant_is_refused() {
        let host = install(ID, Some(&["network:archive.org"]), &HOSTS).await;
        provider(&host).await;
        answer(
            &host.server,
            "/download/Tears-of-Steel/tears_of_steel_1080p.webm",
            ResponseTemplate::new(302)
                .insert_header("location", "https://ia800.us.archive.org/film.webm"),
        )
        .await;
        assert_eq!(
            error_code(host.runtime.source_resolve(ID, "Tears-of-Steel")),
            ErrorCode::PermissionDenied
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn explains_denial_outage_and_a_withdrawn_file() {
        let denied = install(ID, Some(&[]), &HOSTS).await;
        assert_eq!(
            error_code(denied.runtime.source_list(ID, None, None)),
            ErrorCode::PermissionDenied
        );

        let host = install(ID, None, &HOSTS).await;
        answer(
            &host.server,
            "/metadata/Tears-of-Steel",
            ResponseTemplate::new(503),
        )
        .await;
        answer(
            &host.server,
            "/metadata/Caminandes1LlamaDrama",
            ResponseTemplate::new(200).set_body_json(json!({})),
        )
        .await;
        assert_eq!(
            error_code(host.runtime.source_list(ID, None, None)),
            ErrorCode::Unavailable
        );
    }
}

mod tvmaze {
    use super::*;
    use wiremock::matchers::query_param;

    const ID: &str = "org.salokino.tvmaze";
    const HOSTS: [&str; 1] = ["api.tvmaze.com"];

    fn synthetic_show() -> serde_json::Value {
        json!({
            "id": 7,
            "url": "https://www.tvmaze.com/shows/7/synthetic",
            "name": "Synthetic Show",
            "premiered": "2013-05-01",
            "summary": "<p>A <b>synthetic</b> series &amp; more.</p>",
            "image": {"medium": "https://static.tvmaze.com/uploads/images/medium_portrait/1.jpg"},
            "_embedded": {
                "cast": [{"person": {"name": "A. Actor"}, "character": {"name": "Hero"}}],
                "episodes": [
                    {"season": 1, "number": 1, "name": "Pilot", "summary": null,
                     "airdate": "2013-05-01"},
                    {"season": 1, "number": null, "name": "Special"},
                ],
            },
        })
    }

    async fn search(host: &Host, query: &str, response: ResponseTemplate) {
        Mock::given(method("GET"))
            .and(path("/singlesearch/shows"))
            .and(query_param("q", query))
            .respond_with(response)
            .mount(&host.server)
            .await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn matches_a_series_with_its_cast_episodes_and_credit() {
        let host = install(ID, None, &HOSTS).await;
        search(
            &host,
            "synthetic show",
            ResponseTemplate::new(200).set_body_json(synthetic_show()),
        )
        .await;
        let series = host
            .runtime
            .metadata_series(ID, "synthetic show", None)
            .unwrap()
            .unwrap();
        assert_eq!(series.title, "Synthetic Show");
        assert_eq!(series.year, Some(2013));
        assert_eq!(
            series.summary.as_deref(),
            Some("A synthetic series & more.")
        );
        assert_eq!(series.cast[0].character.as_deref(), Some("Hero"));
        assert_eq!(series.episodes.len(), 1);
        assert!(series.attribution.text.contains("CC BY-SA"));
        assert_eq!(
            series.attribution.url.as_deref(),
            Some("https://www.tvmaze.com/shows/7/synthetic")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn no_match_wrong_match_failure_and_denial() {
        let host = install(ID, None, &HOSTS).await;
        search(&host, "nothing", ResponseTemplate::new(404)).await;
        search(
            &host,
            "other",
            ResponseTemplate::new(200).set_body_json(synthetic_show()),
        )
        .await;
        search(&host, "down", ResponseTemplate::new(500)).await;
        for title in ["nothing", "other"] {
            assert_eq!(
                host.runtime.metadata_series(ID, title, None).unwrap(),
                None,
                "{title}"
            );
        }
        assert_eq!(
            error_code(host.runtime.metadata_series(ID, "down", None)),
            ErrorCode::Unavailable
        );
        let denied = install(ID, Some(&[]), &HOSTS).await;
        assert_eq!(
            error_code(denied.runtime.metadata_series(ID, "nothing", None)),
            ErrorCode::PermissionDenied
        );
    }
}

mod sleep_timer {
    use super::*;
    use media_core::extensions::{Tile, TileBody};

    const ID: &str = "org.salokino.sleep-timer";
    const MINUTE: Duration = Duration::from_secs(60);

    /// The active profile, what it plays and a clock the test moves.
    struct Room {
        profile: Mutex<i64>,
        playing: Mutex<bool>,
        stops: Mutex<Vec<i64>>,
        now: Mutex<Instant>,
    }

    impl Room {
        fn advance(&self, time: Duration) {
            *self.now.lock().unwrap() += time;
        }

        fn stops(&self) -> Vec<i64> {
            self.stops.lock().unwrap().clone()
        }
    }

    impl Clock for Room {
        fn now(&self) -> Instant {
            *self.now.lock().unwrap()
        }
    }

    impl Profiles for Room {
        fn active(&self) -> i64 {
            *self.profile.lock().unwrap()
        }

        fn allows_age(&self, _: i64, _: Option<u8>) -> bool {
            true
        }
    }

    impl Playback for Room {
        fn state(&self, profile: i64) -> PlaybackState {
            App.state(profile)
        }

        fn pause(&self, _: i64, _: Option<&str>) -> Result<(), HostError> {
            Ok(())
        }

        fn resume(&self, _: i64, _: Option<&str>) -> Result<(), HostError> {
            Ok(())
        }

        fn stop(&self, profile: i64, _: Option<&str>) -> Result<(), HostError> {
            if !std::mem::take(&mut *self.playing.lock().unwrap()) {
                return Err(HostError::new(ErrorCode::NoSession, "nothing plays"));
            }
            self.stops.lock().unwrap().push(profile);
            Ok(())
        }
    }

    fn room() -> (Arc<Room>, Runtime, tempfile::TempDir) {
        let room = Arc::new(Room {
            profile: Mutex::new(1),
            playing: Mutex::new(true),
            stops: Mutex::default(),
            now: Mutex::new(Instant::now()),
        });
        let data = tempfile::tempdir().unwrap();
        let runtime = start(&room, data.path());
        (room, runtime, data)
    }

    fn start(room: &Arc<Room>, data: &Path) -> Runtime {
        load(
            ID,
            None,
            data,
            Application {
                profiles: room.clone(),
                library: Arc::new(App),
                playback: room.clone(),
                clock: room.clone(),
            },
        )
    }

    fn remaining(tile: &Tile) -> Option<u64> {
        match tile.body {
            TileBody::Countdown { remaining_ms, .. } => Some(remaining_ms),
            _ => None,
        }
    }

    fn render(runtime: &Runtime) -> Option<u64> {
        remaining(&runtime.widget_render(ID).unwrap())
    }

    #[test]
    fn counts_down_and_stops_playback_once_when_it_expires() {
        let (room, runtime, _data) = room();
        let off = runtime.widget_render(ID).unwrap();
        assert_eq!(off.actions.len(), 4);
        assert_eq!(off.actions[1].label, "Stop after 30 minutes");

        let set = runtime.widget_action(ID, "30").unwrap();
        assert_eq!(remaining(&set), Some(30 * 60_000));
        assert_eq!(set.actions[0].id, "cancel");
        room.advance(29 * MINUTE);
        assert!(runtime.fire_due_timers().is_empty());
        assert_eq!(render(&runtime), Some(60_000));
        assert!(room.stops().is_empty());

        room.advance(MINUTE);
        let fired = runtime.fire_due_timers();
        assert!(matches!(fired.as_slice(), [(_, Ok(()))]), "{fired:?}");
        assert_eq!(room.stops(), [1]);
        assert_eq!(render(&runtime), None);
        *room.playing.lock().unwrap() = true;
        room.advance(90 * MINUTE);
        assert!(runtime.fire_due_timers().is_empty());
        assert_eq!(room.stops(), [1]);
    }

    #[test]
    fn nothing_playing_at_expiry_is_not_a_failure() {
        let (room, runtime, _data) = room();
        *room.playing.lock().unwrap() = false;
        runtime.widget_action(ID, "15").unwrap();
        room.advance(15 * MINUTE);
        let fired = runtime.fire_due_timers();
        assert!(matches!(fired.as_slice(), [(_, Ok(()))]), "{fired:?}");
        assert_eq!(runtime.consecutive_failures(ID), Some(0));
    }

    /// Sets a timer, tears it down with `teardown` and lets its time pass.
    fn never_stops_after(teardown: impl FnOnce(&Room, &Runtime, &Path)) {
        let (room, runtime, data) = room();
        runtime.widget_action(ID, "15").unwrap();
        teardown(&room, &runtime, data.path());
        room.advance(24 * 60 * MINUTE);
        runtime.fire_due_timers();
        assert!(room.stops().is_empty());
    }

    #[test]
    fn cancelling_removes_the_timer() {
        never_stops_after(|_, runtime, _| {
            let off = runtime.widget_action(ID, "cancel").unwrap();
            assert_eq!(remaining(&off), None);
        });
    }

    #[test]
    fn disabling_and_updating_cancel_the_timer() {
        never_stops_after(|_, runtime, _| {
            runtime.disabling(ID).unwrap();
            runtime.unload(ID);
        });
    }

    #[test]
    fn uninstalling_cancels_the_timer() {
        never_stops_after(|_, runtime, _| {
            runtime.unload(ID);
            runtime.remove_data(ID).unwrap();
        });
    }

    #[test]
    fn leaving_the_profile_cancels_the_timer_for_good() {
        never_stops_after(|room, runtime, _| {
            *room.profile.lock().unwrap() = 2;
            runtime.profile_left(1);
            assert_eq!(render(runtime), None);
            *room.profile.lock().unwrap() = 1;
            assert_eq!(render(runtime), None);
        });
    }

    #[test]
    fn a_restart_starts_without_the_timer() {
        let (room, runtime, data) = room();
        runtime.widget_action(ID, "15").unwrap();
        drop(runtime);
        let restarted = start(&room, data.path());
        assert_eq!(render(&restarted), None);
        room.advance(60 * MINUTE);
        assert!(restarted.fire_due_timers().is_empty());
        assert!(room.stops().is_empty());
    }
}
