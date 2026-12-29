//! The offline tests run always. Those against a Samba server are ignored by
//! default; they need `SALOKINO_SMB_SERVER` (`host:port` of a server with the
//! share `demo` and the account `demo` / `demo-password`, as the fixture of
//! `scripts/demo-library/samba` from #49), `SALOKINO_SMB_DIR` (the folder it
//! serves, which they write into) and ffmpeg.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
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
        tauri::async_runtime::block_on(async {
            Session::connect(&location, Some(&login(password)))
                .await
                .map(|_| ())
                .unwrap_err()
        })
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

/// A headless mpv reading shares, and the failures it reports.
fn player(app: &App) -> (Mpv, Receiver<Error>) {
    let mpv = Mpv::with_initializer(|init| {
        init.set_option("vo", "null")?;
        init.set_option("ao", "null")?;
        init.set_option("pause", "yes")
    })
    .unwrap();
    let (library, secrets) = (app.library.clone(), app.secrets.clone());
    let (sent, failures) = channel();
    stream::register(
        &mpv,
        stream::Hooks {
            login: Box::new(move |location| library.smb_login(&secrets, location)),
            failed: Box::new(move |_, error| {
                let _ = sent.send(error);
            }),
        },
    )
    .unwrap();
    (mpv, failures)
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

    let (mpv, failures) = player(&app);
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
    assert!(failures.try_recv().is_err());
    mpv.command("stop", &[]).unwrap();
    mpv.command("quit", &[]).unwrap();
}

/// Runs `docker <action>` on the container of the server, named by
/// `SALOKINO_SMB_CONTAINER`.
fn docker(action: &str) {
    let container = std::env::var("SALOKINO_SMB_CONTAINER").expect("set SALOKINO_SMB_CONTAINER");
    let status = std::process::Command::new("docker")
        .args([action, &container])
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "docker {action}");
}

/// Brings the server back even when the test fails.
struct Restore(&'static str);

impl Drop for Restore {
    fn drop(&mut self) {
        docker(self.0);
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// Plays a clip, breaks the server with `break_it`, seeks to what is not read
/// yet and returns the failure reported and how long stopping then takes.
fn break_during_playback(test: &str, break_it: &str, mend: &'static str) -> (Error, Duration) {
    let fixture = Fixture::new(test);
    fixture.clip("clip.mp4");
    let app = app();
    let conn = app.library.open().unwrap();
    let location = fixture.location("demo");
    let password = login("demo-password");
    insert(&conn, &app.secrets, "Demo", &location, Some(&password)).unwrap();
    let (mpv, failures) = player(&app);
    let file = format!("{}/{}/clip.mp4", location.source_url(), fixture.folder);
    mpv.command("loadfile", &[&stream::mpv_url(&file).unwrap()])
        .unwrap();
    wait(&mpv, "first frame", |e| matches!(e, Event::PlaybackRestart));

    let _restore = Restore(mend);
    docker(break_it);
    let asked = Instant::now();
    mpv.command("seek", &["20", "absolute"]).unwrap();
    let error = failures.recv_timeout(Duration::from_secs(60)).unwrap();
    println!("{test}: {error:?} after {:?}", asked.elapsed());
    let stopping = Instant::now();
    mpv.command("stop", &[]).unwrap();
    let stopped = stopping.elapsed();
    mpv.command("quit", &[]).unwrap();
    (error, stopped)
}

// The tests below stop the server for everyone: run with `--test-threads=1`.

#[test]
#[ignore = "stops the Samba container"]
fn outage_a_lost_server_ends_the_read_with_offline() {
    let (error, stopped) = break_during_playback("lost", "stop", "start");
    assert_eq!(error, Error::Offline);
    assert!(stopped < Duration::from_secs(2), "{stopped:?}");
}

#[test]
#[ignore = "pauses the Samba container"]
fn outage_a_silent_server_ends_the_read_after_the_deadline() {
    let (error, stopped) = break_during_playback("silent", "pause", "unpause");
    assert_eq!(error, Error::Offline);
    assert!(stopped < Duration::from_secs(2), "{stopped:?}");
}

#[test]
#[ignore = "pauses the Samba container"]
fn outage_stopping_does_not_wait_for_a_blocked_read_or_open() {
    let fixture = Fixture::new("blocked");
    fixture.clip("clip.mp4");
    let app = app();
    let conn = app.library.open().unwrap();
    let location = fixture.location("demo");
    let password = login("demo-password");
    insert(&conn, &app.secrets, "Demo", &location, Some(&password)).unwrap();
    let (mpv, _failures) = player(&app);
    let url = stream::mpv_url(&format!(
        "{}/{}/clip.mp4",
        location.source_url(),
        fixture.folder
    ))
    .unwrap();
    mpv.command("loadfile", &[&url]).unwrap();
    wait(&mpv, "first frame", |e| matches!(e, Event::PlaybackRestart));

    let _restore = Restore("unpause");
    docker("pause");
    let timed = |what: &str, command: &str, args: &[&str]| {
        let start = Instant::now();
        mpv.command(command, args).unwrap();
        println!("{what}: {:?}", start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(2), "{what}");
    };
    timed("seek into unread data", "seek", &["20", "absolute"]);
    std::thread::sleep(Duration::from_secs(1));
    let start = Instant::now();
    let _: Result<f64, _> = mpv.get_property("time-pos");
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "reading a property"
    );
    timed("stop while reading", "stop", &[]);
    timed("load from a silent server", "loadfile", &[&url]);
    std::thread::sleep(Duration::from_secs(1));
    timed("stop while opening", "stop", &[]);
    mpv.command("quit", &[]).unwrap();
}

#[test]
#[ignore = "stops the Samba container"]
fn outage_the_state_follows_the_server() {
    let fixture = Fixture::new("state");
    let location = fixture.location("demo");
    let state = |password: &str| {
        // The session is dropped inside the runtime, as it has to be.
        tauri::async_runtime::block_on(async {
            Session::connect(&location, Some(&login(password)))
                .await
                .map(|_| ())
        })
    };
    for (break_it, mend) in [("stop", "start"), ("pause", "unpause")] {
        {
            let _restore = Restore(mend);
            docker(break_it);
            let start = Instant::now();
            assert_eq!(state("demo-password"), Err(Error::Offline));
            println!("{break_it}: offline after {:?}", start.elapsed());
            assert!(start.elapsed() < Duration::from_secs(12));
        }
        assert_eq!(state("demo-password"), Ok(()));
    }
}

#[test]
#[ignore = "needs a Samba server"]
fn playing_tells_refused_missing_share_and_removed_file_apart() {
    let fixture = Fixture::new("gone");
    std::fs::write(fixture.local("a.mp4"), b"video").unwrap();
    for (share, password, file, expected) in [
        ("demo", "wrong", "a.mp4", Error::Refused),
        ("absent", "demo-password", "a.mp4", Error::ShareNotFound),
        ("demo", "demo-password", "moved.mp4", Error::NotFound),
    ] {
        let app = app();
        let conn = app.library.open().unwrap();
        let location = fixture.location(share);
        let saved = login(password);
        insert(&conn, &app.secrets, "Demo", &location, Some(&saved)).unwrap();
        let (mpv, failures) = player(&app);
        let path = format!("{}/{}/{file}", location.source_url(), fixture.folder);
        mpv.command("loadfile", &[&stream::mpv_url(&path).unwrap()])
            .unwrap();
        let error = failures.recv_timeout(Duration::from_secs(30)).unwrap();
        assert_eq!(error, expected, "{share} {file}");
        mpv.command("quit", &[]).unwrap();
    }
}
