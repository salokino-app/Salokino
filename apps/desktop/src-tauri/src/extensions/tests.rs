//! Lifecycle of installed extensions, with small WAT guests and a fake player.
use std::io::Write;

use serde_json::json;
use zip::{ZipWriter, write::SimpleFileOptions};

use super::{adapters::AppPlayerStub, *};
use crate::{
    player::Control,
    profiles::{self, Role},
};

const ID: &str = "org.example.tile";
const ADMIN: i64 = 1;

/// A guest answering `widget.*` with a tile and everything else with `null`,
/// or trapping on everything.
fn module(trap: bool) -> Vec<u8> {
    let tile = r#"{"ok":{"title":"Tile","body":{"kind":"text","text":"Hello"}}}"#;
    let null = r#"{"ok":null}"#;
    let packed = |address: u64, text: &str| (address << 32) | text.len() as u64;
    let body = if trap {
        "unreachable".to_owned()
    } else {
        // The request starts with {"op":" and then the operation.
        format!(
            "(select (i64.const {}) (i64.const {})
               (i32.eq (i32.load8_u (i32.add (local.get $ptr) (i32.const 7))) (i32.const 119)))",
            packed(1024, tile),
            packed(2048, null)
        )
    };
    let data = |text: &str| text.replace('"', "\\\"");
    wat::parse_str(format!(
        r#"(module
          (memory (export "memory") 2)
          (data (i32.const 1024) "{}")
          (data (i32.const 2048) "{}")
          (func (export "salokino_abi_version") (result i32) (i32.const 1))
          (func (export "salokino_alloc") (param i32) (result i32) (i32.const 65536))
          (func (export "salokino_call") (param $ptr i32) (param $len i32) (result i64) {body}))"#,
        data(tile),
        data(null)
    ))
    .unwrap()
}

fn package(version: &str, permissions: &[&str], module: &[u8]) -> Vec<u8> {
    let manifest = json!({
        "id": ID, "name": "Tile", "version": version, "author": "A", "description": "D",
        "type": "widget", "permissions": permissions, "entry": "a.wasm",
        "settings": [{"key": "name", "label": "Name", "type": "text", "default": "x"}],
    });
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in [
        ("manifest.json", manifest.to_string().as_bytes()),
        ("a.wasm", module),
    ] {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

struct Setup {
    dir: tempfile::TempDir,
    library: Library,
    extensions: Extensions,
}

fn open(dir: &Path, library: &Library) -> Extensions {
    Extensions::new(library.clone(), dir.to_owned(), Arc::new(AppPlayerStub)).unwrap()
}

fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::new(dir.path().join("library.db"));
    let mut conn = library.open().unwrap();
    profiles::create(&mut conn, "Alex", Role::Admin, Some("1234")).unwrap();
    library.profile.set(ADMIN);
    let extensions = open(dir.path(), &library);
    Setup {
        dir,
        library,
        extensions,
    }
}

const WIDGET: &[&str] = &["ui.home-widget"];

impl Setup {
    fn file(&self, zip: &[u8]) -> PathBuf {
        let path = self.dir.path().join("package.zip");
        fs::write(&path, zip).unwrap();
        path
    }

    fn inspect(&self, zip: &[u8]) -> Result<Preview, String> {
        self.extensions.inspect_file(&self.file(zip))
    }

    fn install(&self, zip: &[u8]) -> Result<String, String> {
        let preview = self.inspect(zip)?;
        self.extensions
            .install(&preview.sha256, &preview.permissions, ADMIN)
    }

    fn only(&self) -> Installed {
        let mut list = self.extensions.list().unwrap();
        assert_eq!(list.len(), 1);
        list.remove(0)
    }

    fn tile(&self) -> bool {
        let widgets = self.extensions.widgets().unwrap();
        widgets.first().is_some_and(|w| w.tile.is_some())
    }

    fn folder(&self, version: &str) -> PathBuf {
        self.dir.path().join(format!("extensions/{ID}/{version}"))
    }
}

#[test]
fn nothing_is_installed_without_the_exact_consent() {
    let s = setup();
    let preview = s
        .inspect(&package("1.0.0", WIDGET, &module(false)))
        .unwrap();
    assert_eq!(preview.new_permissions, ["ui.home-widget"]);
    assert!(s.extensions.install(&preview.sha256, &[], ADMIN).is_err());
    assert!(s.extensions.list().unwrap().is_empty());
    assert!(!s.folder("1.0.0").exists());
    assert_eq!(
        s.extensions
            .install(&preview.sha256, &preview.permissions, ADMIN)
            .unwrap(),
        "Installed Tile."
    );
    assert!(s.tile());
}

#[test]
fn lives_through_configure_disable_enable_restart_and_uninstall() {
    let s = setup();
    s.install(&package("1.0.0", WIDGET, &module(false)))
        .unwrap();
    let values = Map::from_iter([("name".to_owned(), json!("Sam"))]);
    s.extensions.configure(ID, values).unwrap();
    let unknown = Map::from_iter([("other".to_owned(), json!(1))]);
    assert!(s.extensions.configure(ID, unknown).is_err());

    s.extensions.set_enabled(ID, false).unwrap();
    assert!(!s.tile());
    assert_eq!(s.only().disabled_reason.as_deref(), Some("user"));
    s.extensions.set_enabled(ID, true).unwrap();

    let restarted = open(s.dir.path(), &s.library);
    restarted.load_installed().unwrap();
    assert!(restarted.widgets().unwrap()[0].tile.is_some());
    assert_eq!(restarted.list().unwrap()[0].settings[0].value, "Sam");

    assert_eq!(restarted.uninstall(ID).unwrap(), "Uninstalled Tile.");
    assert!(restarted.list().unwrap().is_empty());
    assert!(!s.folder("1.0.0").exists());
    let left: i64 = s
        .library
        .open()
        .unwrap()
        .query_row("SELECT count(*) FROM extension_permission", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn an_update_asks_again_and_keeps_the_old_version_until_then() {
    let s = setup();
    s.install(&package("1.0.0", WIDGET, &module(false)))
        .unwrap();
    let more = package("2.0.0", &["ui.home-widget", "storage"], &module(false));
    let preview = s.inspect(&more).unwrap();
    assert_eq!(preview.new_permissions, ["storage"]);
    assert_eq!(preview.installed_version.as_deref(), Some("1.0.0"));
    // Accepting only what was accepted before is not consent.
    let old = vec!["ui.home-widget".to_owned()];
    assert!(s.extensions.install(&preview.sha256, &old, ADMIN).is_err());
    assert_eq!(s.only().version, "1.0.0");
    assert_eq!(s.only().permissions, ["ui.home-widget"]);

    s.extensions.set_enabled(ID, false).unwrap();
    s.extensions
        .install(&preview.sha256, &preview.permissions, ADMIN)
        .unwrap();
    let installed = s.only();
    assert_eq!(installed.version, "2.0.0");
    assert_eq!(installed.permissions, ["storage", "ui.home-widget"]);
    assert!(!installed.enabled);
    assert!(!s.folder("1.0.0").exists());
}

#[test]
fn refuses_reinstalls_and_downgrades() {
    let s = setup();
    let first = package("1.0.0", WIDGET, &module(false));
    s.install(&first).unwrap();
    assert!(s.inspect(&first).unwrap_err().contains("already installed"));
    let other = package("1.0.0+build", WIDGET, &module(false));
    assert!(s.inspect(&other).unwrap_err().contains("different package"));
    let older = package("0.9.0", WIDGET, &module(false));
    assert!(s.inspect(&older).unwrap_err().contains("older"));
    assert_eq!(s.inspect(b"junk").unwrap_err(), INVALID);
    let broken = package("2.0.0", WIDGET, b"not wasm");
    assert_eq!(s.inspect(&broken).unwrap_err(), INVALID);
}

#[test]
fn a_version_that_does_not_start_leaves_the_previous_one_running() {
    let s = setup();
    let error = s
        .install(&package("1.0.0", WIDGET, &module(true)))
        .unwrap_err();
    assert!(error.ends_with("Tile was not installed."), "{error}");
    assert!(s.extensions.list().unwrap().is_empty());

    s.install(&package("1.0.0", WIDGET, &module(false)))
        .unwrap();
    let error = s
        .install(&package("2.0.0", WIDGET, &module(true)))
        .unwrap_err();
    assert!(error.contains("Version 1.0.0"), "{error}");
    assert_eq!(s.only().version, "1.0.0");
    assert!(s.tile());
    assert!(!s.folder("2.0.0").exists());
}

#[test]
fn installs_from_a_catalogue_only_what_it_describes() {
    let s = setup();
    let zip = package("1.0.0", WIDGET, &module(false));
    let catalogue = s.dir.path().join("catalogue");
    fs::create_dir(&catalogue).unwrap();
    fs::write(catalogue.join("tile.zip"), &zip).unwrap();
    let index = |digest: &str| {
        let entry = json!({"file": "tile.zip", "id": ID, "name": "Tile", "version": "1.0.0",
            "description": "D", "permissions": WIDGET, "sha256": digest});
        fs::write(
            catalogue.join("index.json"),
            json!({"packages": [entry]}).to_string(),
        )
        .unwrap();
    };
    index(&"0".repeat(64));
    assert_eq!(
        s.extensions
            .inspect_listed(&catalogue, "tile.zip")
            .unwrap_err(),
        CHECKSUM
    );
    index(&package::sha256(&zip));
    assert!(
        s.extensions
            .inspect_listed(&catalogue, "../package.zip")
            .is_err()
    );
    assert_eq!(s.extensions.catalog(&catalogue).unwrap()[0].name, "Tile");
    s.extensions.inspect_listed(&catalogue, "tile.zip").unwrap();
}

#[test]
fn repeated_failures_disable_the_extension_for_good() {
    let s = setup();
    s.install(&package("1.0.0", WIDGET, &module(false)))
        .unwrap();
    // The installed module starts failing.
    fs::write(s.folder("1.0.0").join("a.wasm"), module(true)).unwrap();
    s.extensions.set_enabled(ID, false).unwrap();
    let conn = s.library.open().unwrap();
    conn.execute("UPDATE installed_extension SET is_enabled = 1", [])
        .unwrap();
    s.extensions.load_installed().unwrap();
    for _ in 0..2 {
        assert!(s.extensions.widgets().unwrap()[0].error.is_some());
    }
    let error = s.extensions.widgets().unwrap().remove(0).error.unwrap();
    assert_eq!(error, stopped("Tile"));
    assert!(s.extensions.widgets().unwrap().is_empty());
    assert_eq!(s.only().disabled_reason.as_deref(), Some("failures"));
}

#[test]
fn the_age_adapter_follows_parental_control() {
    use media_core::extensions::Profiles as _;
    let s = setup();
    let mut conn = s.library.open().unwrap();
    profiles::create(&mut conn, "Kid", Role::Viewer, None).unwrap();
    let rules = crate::parental::Rules {
        max_age_rating: 7,
        allow_explicit: false,
    };
    crate::parental::set(&mut conn, ADMIN, 2, rules, Some("2580")).unwrap();
    let adapter = Profiles(s.library.clone());
    assert!(adapter.allows_age(ADMIN, None));
    assert!(adapter.allows_age(2, Some(7)));
    assert!(!adapter.allows_age(2, Some(12)));
    assert!(!adapter.allows_age(2, None));
    assert!(!adapter.allows_age(99, Some(0)));
}

#[test]
fn playback_commands_reach_only_the_owner_session() {
    use media_core::extensions::Playback as _;

    struct One(Current);
    impl Player for One {
        fn current(&self) -> Option<Current> {
            Some(self.0.clone())
        }
        fn control(&self, owner: &dyn Fn(&Current) -> bool, _: Control) -> Result<bool, String> {
            Ok(owner(&self.0))
        }
    }

    let playback = Playback(Arc::new(One(Current {
        session: 5,
        profile: ADMIN,
        title: Some("Sita".into()),
        paused: false,
        position_ms: 1,
        duration_ms: None,
    })));
    assert_eq!(playback.state(ADMIN).session.as_deref(), Some("5"));
    assert_eq!(playback.state(ADMIN).title.as_deref(), Some("Sita"));
    assert_eq!(playback.state(2).session, None);
    assert!(playback.stop(ADMIN, Some("5")).is_ok());
    assert!(playback.stop(ADMIN, Some("4")).is_err());
    assert!(playback.stop(2, None).is_err());
}

/// A provider whose answer is `response`, whatever it is asked.
fn provider(response: &str) -> Vec<u8> {
    let data = response.replace('"', "\\\"");
    wat::parse_str(format!(
        r#"(module
          (memory (export "memory") 2)
          (data (i32.const 1024) "{data}")
          (func (export "salokino_abi_version") (result i32) (i32.const 1))
          (func (export "salokino_alloc") (param i32) (result i32) (i32.const 65536))
          (func (export "salokino_call") (param $ptr i32) (param $len i32) (result i64)
            (select (i64.const {}) (i64.const {})
              (i32.eq (i32.load8_u (i32.add (local.get $ptr) (i32.const 7))) (i32.const 109))))
          (data (i32.const 2048) "{}"))"#,
        (1024u64 << 32) | response.len() as u64,
        (2048u64 << 32) | r#"{"ok":null}"#.len() as u64,
        r#"{"ok":null}"#.replace('"', "\\\""),
    ))
    .unwrap()
}

fn provider_package(version: &str, response: &str) -> Vec<u8> {
    let manifest = json!({
        "id": "org.example.series", "name": "Series", "version": version, "author": "A",
        "description": "D", "type": "information-provider", "permissions": [], "entry": "a.wasm",
    });
    let module = provider(response);
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in [
        ("manifest.json", manifest.to_string().as_bytes()),
        ("a.wasm", &module[..]),
    ] {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn series_information_is_cached_and_leaves_library_metadata_alone() {
    let s = setup();
    let films = s.dir.path().join("films");
    fs::create_dir(&films).unwrap();
    let episode = films.join("Caminandes.S01E02.mkv");
    fs::write(&episode, "x").unwrap();
    let conn = s.library.open().unwrap();
    conn.execute(
        "INSERT INTO source (name, path) VALUES ('a', ?1)",
        [films.to_str()],
    )
    .unwrap();
    conn.execute_batch(
        "INSERT INTO media_file (source_id, path, kind, size_bytes, modified_at)
         VALUES (1, 'Caminandes.S01E02.mkv', 'video', 1, 'x');
         INSERT INTO media_metadata (file_id, tmdb_id, media_type, title, summary)
         VALUES (1, 1, 'episode', 'Mine', 'My correction');",
    )
    .unwrap();
    let path = episode.to_str().unwrap();
    assert!(s.extensions.series_info(path).unwrap().info.is_none());

    let answer = r#"{"ok":{"provider_id":"1","title":"Caminandes","summary":"Theirs","episodes":[{"season":1,"episode":2,"title":"Gran Dillama"}],"attribution":{"text":"Credit","url":"https://example.org/"}}}"#;
    s.install(&provider_package("1.0.0", answer)).unwrap();
    let info = s.extensions.series_info(path).unwrap().info.unwrap();
    assert_eq!(info.summary.as_deref(), Some("Theirs"));
    assert_eq!(info.episode_title.as_deref(), Some("Gran Dillama"));
    let kept: (String, String) = conn
        .query_row("SELECT title, summary FROM media_metadata", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(kept, ("Mine".into(), "My correction".into()));

    // A failing provider keeps the earlier answer once it is stale.
    let failing = r#"{"error":{"code":"unavailable","message":"down"}}"#;
    s.install(&provider_package("2.0.0", failing)).unwrap();
    conn.execute(
        "UPDATE extension_series SET fetched_at = '2000-01-01T00:00:00Z'",
        [],
    )
    .unwrap();
    let stale = s.extensions.series_info(path).unwrap();
    assert_eq!(stale.info.unwrap().summary.as_deref(), Some("Theirs"));
    assert_eq!(
        stale.error.unwrap(),
        "The service of Series is unavailable."
    );
    assert!(
        s.extensions
            .series_info("/etc/Secret.S01E01.mkv")
            .unwrap()
            .info
            .is_none()
    );

    // Only pictures of what was shown to the profile are fetched.
    assert_eq!(
        s.extensions
            .artwork("org.example.series", "https://example.org/other.png")
            .unwrap_err(),
        "Series did not show that picture."
    );
    s.extensions.uninstall("org.example.series").unwrap();
    assert!(s.extensions.series_info(path).unwrap().info.is_none());
}

#[test]
fn music_in_the_library_follows_the_explicit_flag() {
    let s = setup();
    let music = s.dir.path().join("music");
    fs::create_dir(&music).unwrap();
    let conn = s.library.open().unwrap();
    conn.execute(
        "INSERT INTO source (name, path) VALUES ('m', ?1)",
        [music.to_str()],
    )
    .unwrap();
    conn.execute_batch(
        "INSERT INTO media_file (source_id, path, kind, size_bytes, modified_at)
         VALUES (1, 'clean.mp3', 'audio', 1, 'x'), (1, 'rude.mp3', 'audio', 1, 'x');
         INSERT INTO artist (name, sort_name) VALUES ('A', 'a');
         INSERT INTO album (artist_id, title, sort_title, year) VALUES (1, 'B', 'b', 2001);
         INSERT INTO track (file_id, album_id, title, sort_title, is_explicit, file_modified_at)
         VALUES (1, 1, 'Clean song', 'c', 0, 'x'), (2, 1, 'Rude song', 'r', 1, 'x');
         INSERT INTO profile (id, name, role, kind) VALUES (7, 'Kid', 'viewer', 'child');
         INSERT INTO parental_control (profile_id, max_age_rating, allow_explicit, pin_hash)
         VALUES (7, 7, 0, 'x');",
    )
    .unwrap();
    let library = Profiles(s.library.clone());
    let items = media_core::extensions::Library::list(&library, 7, Some("song"), 0, 10).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(
        (
            items[0].kind.as_str(),
            items[0].title.as_str(),
            items[0].year
        ),
        ("track", "Clean song", Some(2001))
    );
    assert!(media_core::extensions::Profiles::allows_audio(
        &library, 7, false
    ));
    assert!(!media_core::extensions::Profiles::allows_audio(
        &library, 7, true
    ));
}
