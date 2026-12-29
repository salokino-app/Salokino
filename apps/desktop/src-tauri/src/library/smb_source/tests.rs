//! The offline tests run always. Those against a Samba server are ignored by
//! default; they need `SALOKINO_SMB_SERVER` (`host:port` of a server with the
//! share `demo` and the account `demo` / `demo-password`, as the fixture of
//! `scripts/demo-library/samba` from #49), `SALOKINO_SMB_DIR` (the folder it
//! serves, which they write into) and ffmpeg.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use libmpv2::{Mpv, events::Event};

use super::*;
use crate::{secrets::MemoryKeyring, smb::stream};

struct App {
    dir: tempfile::TempDir,
    library: Library,
    secrets: Secrets,
}

fn app() -> App {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::new(dir.path().join("library.db"));
    let secrets = Secrets::new(
        Arc::new(MemoryKeyring::default()),
        dir.path().join("vault.json"),
    );
    App {
        dir,
        library,
        secrets,
    }
}

fn login(password: &str) -> SourceCredential {
    SourceCredential {
        username: "demo".into(),
        password: Zeroizing::new(password.into()),
        domain: None,
    }
}

#[test]
fn keeps_only_the_credential_reference_in_the_database() {
    let app = app();
    let conn = app.library.open().unwrap();
    let location = Location::share("NAS", "media").unwrap();
    let password = login("s3cret-password");
    let id = insert(&conn, &app.secrets, " NAS ", &location, Some(&password)).unwrap();
    assert_eq!(super::location(&conn, id).unwrap(), Some(location.clone()));
    let found = app.library.smb_login(&app.secrets, &location).unwrap();
    assert_eq!(found.unwrap().password.as_str(), "s3cret-password");
    drop(conn);
    for file in std::fs::read_dir(app.dir.path()).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!bytes.windows(15).any(|w| w == b"s3cret-password"));
    }
}

#[test]
fn refuses_a_share_already_added_and_an_empty_name() {
    let app = app();
    let conn = app.library.open().unwrap();
    let location = Location::share("nas", "Media").unwrap();
    insert(&conn, &app.secrets, "A", &location, None).unwrap();
    let again = Location::share("NAS", "media").unwrap();
    let error = insert(&conn, &app.secrets, "B", &again, None).unwrap_err();
    assert!(error.contains("already"), "{error}");
    let other = Location::share("nas", "other").unwrap();
    assert!(insert(&conn, &app.secrets, " ", &other, None).is_err());
}

#[test]
fn a_login_that_cannot_be_saved_adds_nothing() {
    let app = app();
    let conn = app.library.open().unwrap();
    let location = Location::share("nas", "media").unwrap();
    let mut nameless = login("p");
    nameless.username = " ".into();
    assert!(insert(&conn, &app.secrets, "A", &location, Some(&nameless)).is_err());
    let count: i64 = conn
        .query_row("SELECT count(*) FROM source", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

struct Fixture {
    server: String,
    share_dir: PathBuf,
    /// Unique to the test, so that tests can share the server.
    folder: String,
}

impl Fixture {
    fn new(test: &str) -> Self {
        let var = |name| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let fixture = Self {
            server: var("SALOKINO_SMB_SERVER"),
            share_dir: var("SALOKINO_SMB_DIR").into(),
            folder: format!("test-{test}"),
        };
        let _ = std::fs::remove_dir_all(fixture.local(""));
        std::fs::create_dir_all(fixture.local("Sub folder")).unwrap();
        fixture
    }

    fn local(&self, path: &str) -> PathBuf {
        self.share_dir.join(&self.folder).join(path)
    }

    fn location(&self, share: &str) -> Location {
        Location::share(&self.server, share).unwrap()
    }

    fn clip(&self, path: &str) {
        let status = std::process::Command::new("ffmpeg")
            .args(["-loglevel", "error", "-y", "-f", "lavfi", "-i"])
            .arg("testsrc=size=640x360:rate=25")
            .args(["-t", "24", "-pix_fmt", "yuv420p", "-g", "50", "-b:v", "1M"])
            .arg(self.local(path))
            .status()
            .unwrap();
        assert!(status.success());
    }
}

fn paths(conn: &Connection) -> Vec<(String, String)> {
    let mut stmt = conn
        .prepare("SELECT path, kind FROM media_file ORDER BY path")
        .unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
#[ignore = "needs a Samba server"]
fn scans_the_share_into_the_library() {
    let fixture = Fixture::new("scan");
    std::fs::write(fixture.local("Sub folder/Film #1 (é).mkv"), b"video").unwrap();
    std::fs::write(fixture.local("song.flac"), b"audio").unwrap();
    std::fs::write(fixture.local("notes.txt"), b"text").unwrap();
    std::fs::write(fixture.local(".hidden.mp4"), b"video").unwrap();
    let app = app();
    let mut conn = app.library.open().unwrap();
    let location = fixture.location("demo");
    let password = login("demo-password");
    let id = insert(&conn, &app.secrets, "Demo", &location, Some(&password)).unwrap();
    let run = |conn: &mut Connection| {
        scan(conn, &app.secrets, id, &location, &mut |_| {}).unwrap();
        paths(conn)
            .into_iter()
            .filter_map(|(path, kind)| {
                Some((
                    path.strip_prefix(&format!("{}/", fixture.folder))?.into(),
                    kind,
                ))
            })
            .collect::<Vec<(String, String)>>()
    };
    let file = |path: &str, kind: &str| (path.to_string(), kind.to_string());
    assert_eq!(
        run(&mut conn),
        [
            file("Sub folder/Film #1 (é).mkv", "video"),
            file("song.flac", "audio")
        ]
    );
    let stored = format!("{}/{}/song.flac", location.source_url(), fixture.folder);
    assert!(app.library.contains_file(&stored));

    std::fs::remove_file(fixture.local("song.flac")).unwrap();
    std::fs::write(fixture.local("new.mp3"), b"audio").unwrap();
    assert_eq!(
        run(&mut conn),
        [
            file("Sub folder/Film #1 (é).mkv", "video"),
            file("new.mp3", "audio")
        ]
    );
}

#[test]
#[ignore = "needs a Samba server"]
fn tells_refused_missing_and_unreachable_apart() {
    let fixture = Fixture::new("errors");
    let connect = |location: Location, password: &str| {
        tauri::async_runtime::block_on(Session::connect(&location, Some(&login(password))))
            .map(|_| ())
            .unwrap_err()
    };
    assert_eq!(connect(fixture.location("demo"), "wrong"), Error::Refused);
    assert_eq!(
        connect(fixture.location("absent"), "demo-password"),
        Error::ShareNotFound
    );
    let nobody = Location::share("127.0.0.1:9", "demo").unwrap();
    assert_eq!(connect(nobody, "demo-password"), Error::Offline);
}

#[test]
#[ignore = "needs a Samba server"]
fn reads_at_any_position() {
    let fixture = Fixture::new("read");
    let bytes: Vec<u8> = (0..1_048_699u32)
        .map(|o| (o ^ (o >> 8) ^ (o >> 16)) as u8)
        .collect();
    std::fs::write(fixture.local("pattern.bin"), &bytes).unwrap();
    tauri::async_runtime::block_on(async {
        let session = Session::connect(&fixture.location("demo"), Some(&login("demo-password")))
            .await
            .unwrap();
        let (file, size) = session
            .open_file(&format!("{}/pattern.bin", fixture.folder))
            .await
            .unwrap();
        assert_eq!(size, bytes.len() as u64);
        for offset in [0, 700_000, 65_536, bytes.len() - 10] {
            let mut buffer = [0; 1000];
            let count = file
                .read_block(&mut buffer, offset as u64, None, false)
                .await
                .unwrap();
            assert!(count > 0);
            assert_eq!(buffer[..count], bytes[offset..offset + count]);
        }
        session.close().await;
    });
}

/// Waits for an event of `mpv` that `wanted` accepts.
fn wait(mpv: &Mpv, what: &str, mut wanted: impl FnMut(&Event) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        match mpv.wait_event(0.2) {
            Some(Ok(event)) if wanted(&event) => return,
            Some(Err(error)) => panic!("{what}: {error}"),
            _ => {}
        }
    }
    panic!("no {what}");
}

#[test]
#[ignore = "needs a Samba server and ffmpeg"]
fn mpv_plays_and_seeks_a_file_of_the_share() {
    let fixture = Fixture::new("play");
    fixture.clip("Sub folder/Clip #2.mp4");
    let app = app();
    let mut conn = app.library.open().unwrap();
    let location = fixture.location("demo");
    let password = login("demo-password");
    let id = insert(&conn, &app.secrets, "Demo", &location, Some(&password)).unwrap();
    scan(&mut conn, &app.secrets, id, &location, &mut |_| {}).unwrap();

    let mpv = Mpv::with_initializer(|init| {
        init.set_option("vo", "null")?;
        init.set_option("ao", "null")?;
        init.set_option("pause", "yes")
    })
    .unwrap();
    let (library, secrets) = (app.library.clone(), app.secrets.clone());
    stream::register(
        &mpv,
        Box::new(move |location| library.smb_login(&secrets, location)),
    )
    .unwrap();
    let url = stream::mpv_url(&format!(
        "{}/{}/Sub folder/Clip #2.mp4",
        location.source_url(),
        fixture.folder
    ))
    .unwrap();
    assert!(!url.contains("demo-password"));
    mpv.command("loadfile", &[&url]).unwrap();
    wait(&mpv, "loaded file", |e| matches!(e, Event::FileLoaded));
    let duration: f64 = mpv.get_property("duration").unwrap();
    assert!((duration - 24.0).abs() < 0.5, "{duration}");
    wait(&mpv, "first frame", |e| matches!(e, Event::PlaybackRestart));
    mpv.command("seek", &["18", "absolute+exact"]).unwrap();
    wait(&mpv, "seek", |e| matches!(e, Event::PlaybackRestart));
    let position: f64 = mpv.get_property("time-pos").unwrap();
    assert!((position - 18.0).abs() < 0.5, "{position}");
    mpv.command("stop", &[]).unwrap();
    mpv.command("quit", &[]).unwrap();
}
