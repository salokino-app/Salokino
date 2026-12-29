use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Arc,
    thread,
};

use tauri::{
    Manager,
    test::{MockRuntime, mock_builder, mock_context, noop_assets},
};
use tempfile::TempDir;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

use super::{
    commands::{download_cancel, download_list, download_remove, download_retry},
    transfer::Failure,
    worker::run_next,
    *,
};
use crate::{
    auth::Auth,
    library::credentials::{self, SourceCredential},
    parental::Rules,
    profiles::{self, Role},
    secrets::{MemoryKeyring, Secrets},
};

struct Fixture {
    dir: TempDir,
    app: tauri::App<MockRuntime>,
    server: MockServer,
    admin: i64,
    viewer: i64,
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(1)
        .build()
        .unwrap()
}

impl Fixture {
    fn new(rt: &tokio::runtime::Runtime) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::new(dir.path().join("library.db"));
        let mut conn = library.open().unwrap();
        let admin = profiles::create(&mut conn, "Alex", Role::Admin, Some("1234"))
            .unwrap()
            .0
            .id;
        let viewer = profiles::create(&mut conn, "Sam", Role::Viewer, None)
            .unwrap()
            .0
            .id;
        let app = mock_builder()
            .manage(library)
            .manage(Downloads::new(dir.path().join("downloads")))
            .manage(Secrets::new(
                Arc::new(MemoryKeyring::default()),
                dir.path().join("vault.json"),
            ))
            .build(mock_context(noop_assets()))
            .unwrap();
        let server = rt.block_on(MockServer::start());
        Self {
            dir,
            app,
            server,
            admin,
            viewer,
        }
    }

    fn conn(&self) -> Connection {
        self.app.state::<Library>().open().unwrap()
    }

    fn downloads(&self) -> tauri::State<'_, Downloads> {
        self.app.state::<Downloads>()
    }

    /// A podcast episode whose enclosure is `url`.
    fn episode(&self, url: &str, explicit: bool) -> MediaRef {
        let conn = self.conn();
        conn.execute(
            "INSERT OR IGNORE INTO podcast (id, feed_url, title, sort_title)
             VALUES (1, 'https://example.org/feed', 'Show', 'show')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO podcast_episode (podcast_id, guid, title, sort_title, enclosure_url, is_explicit)
             VALUES (1, ?1, 'Episode', 'episode', ?1, ?2)",
            params![url, explicit],
        )
        .unwrap();
        MediaRef {
            media_kind: MediaKind::PodcastEpisode,
            media_id: conn.last_insert_rowid(),
        }
    }

    fn serve(&self, rt: &tokio::runtime::Runtime, at: &str, response: ResponseTemplate) -> String {
        rt.block_on(
            Mock::given(method("GET"))
                .and(path(at))
                .respond_with(response)
                .mount(&self.server),
        );
        format!("{}{at}", self.server.uri())
    }

    fn run(&self) {
        while run_next(self.app.handle()).unwrap() {}
    }

    fn job(&self, id: i64) -> (String, Option<String>) {
        self.conn()
            .query_row(
                "SELECT status, error FROM download_job WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir.path().join("downloads"))
            .map(|entries| {
                entries
                    .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }
}

fn audio(bytes: usize) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_bytes(vec![7; bytes])
}

#[test]
fn a_complete_copy_is_published_and_removed_without_touching_the_original() {
    let rt = runtime();
    let fx = Fixture::new(&rt);
    let url = fx.serve(&rt, "/e.mp3", audio(1000));
    let item = fx.episode(&url, false);
    let id = add(&fx.conn(), fx.viewer, item).unwrap();
    assert!(offline_copy(&fx.conn(), fx.viewer, &url).is_none());
    fx.run();

    assert_eq!(fx.job(id), ("complete".into(), None));
    assert_eq!(fx.files(), [format!("salokino-dl-{id}.mp3")]);
    let copy = offline_copy(&fx.conn(), fx.viewer, &url).unwrap();
    assert_eq!(std::fs::read(&copy).unwrap().len(), 1000);
    assert_eq!(used(&fx.conn()).unwrap(), 1000);
    // Another profile does not get someone else's copy.
    assert!(offline_copy(&fx.conn(), fx.admin, &url).is_none());
    // Asking again keeps the copy.
    assert_eq!(add(&fx.conn(), fx.viewer, item).unwrap(), id);
    assert_eq!(fx.job(id).0, "complete");

    // The source goes away: the copy stays.
    rt.block_on(fx.server.reset());
    assert!(offline_copy(&fx.conn(), fx.viewer, &url).is_some());

    remove(&fx.conn(), &fx.downloads(), id).unwrap();
    assert!(fx.files().is_empty());
    assert_eq!(fx.job(id).0, "removed");
    assert!(list(&fx.conn(), Some(fx.viewer)).unwrap().is_empty());
    assert!(offline_copy(&fx.conn(), fx.viewer, &url).is_none());
}

#[test]
fn failures_leave_nothing_available_and_can_be_retried() {
    let rt = runtime();
    let fx = Fixture::new(&rt);
    let gone = fx.serve(&rt, "/gone.mp3", ResponseTemplate::new(404));
    let page = fx.serve(
        &rt,
        "/page.mp3",
        ResponseTemplate::new(200).set_body_raw("<html>", "text/html"),
    );
    let local = fx.serve(
        &rt,
        "/local.mp3",
        ResponseTemplate::new(302).insert_header("Location", "file:///etc/passwd"),
    );
    for (url, message) in [
        (&gone, "404"),
        (&page, "web page"),
        (&local, "answered 302"),
    ] {
        let id = add(&fx.conn(), fx.viewer, fx.episode(url, false)).unwrap();
        fx.run();
        let (status, error) = fx.job(id);
        assert_eq!(status, "failed", "{url}");
        let error = error.unwrap();
        assert!(error.contains(message), "{url}: {error}");
        assert!(offline_copy(&fx.conn(), fx.viewer, url).is_none());
        retry(&fx.conn(), &fx.downloads(), id).unwrap();
        assert_eq!(fx.job(id), ("queued".into(), None));
        cancel(&fx.conn(), &fx.downloads(), id).unwrap();
        assert_eq!(fx.job(id).0, "cancelled");
    }
    assert!(fx.files().is_empty());
}

#[test]
fn a_cut_connection_is_an_interrupted_transfer() {
    let rt = runtime();
    let fx = Fixture::new(&rt);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/cut.mp3", listener.local_addr().unwrap());
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0; 1024];
        let _ = stream.read(&mut request);
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\n\r\nshort");
    });
    let id = add(&fx.conn(), fx.viewer, fx.episode(&url, false)).unwrap();
    fx.run();
    let (status, error) = fx.job(id);
    assert_eq!(status, "failed");
    assert!(error.unwrap().contains("interrupted"));
    assert!(fx.files().is_empty());
}

#[test]
fn the_storage_limit_and_a_full_disk_are_reported() {
    let rt = runtime();
    let fx = Fixture::new(&rt);
    let url = fx.serve(&rt, "/big.mp3", audio(1000));
    save_settings(&fx.conn(), fx.admin, None, 999).unwrap();
    let id = add(&fx.conn(), fx.viewer, fx.episode(&url, false)).unwrap();
    fx.run();
    assert!(fx.job(id).1.unwrap().contains("storage limit"));
    assert!(fx.files().is_empty());

    struct Full;
    impl Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::StorageFull.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let (_keep, mut cancelled) = watch::channel(false);
    let mut progress = |_, _| {};
    let mut sink = transfer::Sink {
        file: &mut Full,
        room: u64::MAX,
        done: 0,
        progress: &mut progress,
    };
    let result = rt.block_on(transfer::run(
        transfer::From::Web(url),
        &mut sink,
        &mut cancelled,
    ));
    assert_eq!(result, Err(Failure::Failed("The disk is full.".into())));
}

#[test]
fn a_restart_fails_interrupted_jobs_and_deletes_partial_files() {
    let rt = runtime();
    let fx = Fixture::new(&rt);
    let folder = fx.dir.path().join("downloads");
    std::fs::create_dir_all(&folder).unwrap();
    let id = add(
        &fx.conn(),
        fx.viewer,
        fx.episode("https://example.org/a.mp3", false),
    )
    .unwrap();
    let local = folder.join(format!("salokino-dl-{id}.mp3"));
    fx.conn()
        .execute(
            "UPDATE download_job SET status = 'downloading', local_path = ?1",
            [local.to_str().unwrap()],
        )
        .unwrap();
    std::fs::write(folder.join(format!("salokino-dl-{id}.mp3.part")), "half").unwrap();
    std::fs::write(folder.join("salokino-dl-999.mkv"), "orphan").unwrap();
    std::fs::write(folder.join("holiday.mkv"), "mine").unwrap();

    worker::recover(&fx.app.state::<Library>(), &fx.downloads()).unwrap();
    assert_eq!(fx.job(id).0, "failed");
    assert_eq!(fx.files(), ["holiday.mkv"]);
}

#[test]
fn parental_rules_apply_to_adding_and_listing() {
    let rt = runtime();
    let fx = Fixture::new(&rt);
    let conn = fx.conn();
    let child = fx.viewer;
    let rules = Rules {
        max_age_rating: 12,
        allow_explicit: false,
    };
    crate::parental::set(&mut fx.conn(), fx.admin, child, rules, Some("2580")).unwrap();
    let explicit = fx.episode("https://example.org/x.mp3", true);
    assert!(
        add(&conn, child, explicit)
            .unwrap_err()
            .contains("may not download")
    );
    let clean = fx.episode("https://example.org/y.mp3", false);
    add(&conn, child, clean).unwrap();
    // The rules changed after the download was queued.
    conn.execute(
        "UPDATE podcast_episode SET is_explicit = 1 WHERE id = ?1",
        [clean.media_id],
    )
    .unwrap();
    assert_eq!(
        list(&conn, Some(child)).unwrap()[0].title,
        "Restricted item"
    );
    fx.run();
    assert!(
        list(&conn, Some(child)).unwrap()[0]
            .error
            .as_deref()
            .unwrap()
            .contains("may not download")
    );
}

#[test]
fn only_whole_allowed_copies_of_videos_count_as_downloaded() {
    let rt = runtime();
    let fx = Fixture::new(&rt);
    let conn = fx.conn();
    conn.execute(
        "INSERT INTO source (name, path, kind) VALUES ('nas', 'smb://nas/demo', 'smb')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO media_file (source_id, path, kind, size_bytes, modified_at)
         VALUES (?1, 'film.mkv', 'video', 3, 0)",
        [conn.last_insert_rowid()],
    )
    .unwrap();
    let item = MediaRef {
        media_kind: MediaKind::Film,
        media_id: conn.last_insert_rowid(),
    };
    let id = add(&conn, fx.viewer, item).unwrap();
    assert!(offline_videos(&conn, fx.viewer).unwrap().is_empty());

    // As the worker leaves a finished transfer.
    let copy = fx.dir.path().join("copy.mkv");
    std::fs::write(&copy, b"abc").unwrap();
    conn.execute(
        "UPDATE download_job SET status = 'complete', local_path = ?2,
             done_bytes = 3, total_bytes = 3 WHERE id = ?1",
        params![id, copy.to_str().unwrap()],
    )
    .unwrap();
    let listed = offline_videos(&conn, fx.viewer).unwrap();
    assert_eq!(listed.len(), 1);
    assert!(listed[0].ends_with("film.mkv"));
    assert!(offline_videos(&conn, fx.admin).unwrap().is_empty());

    // The title is unrated: a kids profile may not see it any more.
    let rules = Rules {
        max_age_rating: 12,
        allow_explicit: false,
    };
    crate::parental::set(&mut fx.conn(), fx.admin, fx.viewer, rules, Some("2580")).unwrap();
    assert!(offline_videos(&conn, fx.viewer).unwrap().is_empty());
    crate::parental::remove(&mut fx.conn(), fx.viewer).unwrap();

    std::fs::remove_file(copy).unwrap();
    assert!(offline_videos(&conn, fx.viewer).unwrap().is_empty());
}

#[test]
fn folders_among_sources_and_odd_file_names_are_refused() {
    let rt = runtime();
    let fx = Fixture::new(&rt);
    let videos = fx.dir.path().join("videos");
    std::fs::create_dir_all(videos.join("inside")).unwrap();
    let conn = fx.conn();
    conn.execute(
        "INSERT INTO source (name, path) VALUES ('v', ?1)",
        [videos.canonicalize().unwrap().to_str().unwrap()],
    )
    .unwrap();
    for folder in [
        videos.join("inside"),
        fx.dir.path().into(),
        "relative".into(),
    ] {
        let folder = folder.to_str().unwrap();
        assert!(
            save_settings(&conn, fx.admin, Some(folder), 1).is_err(),
            "{folder}"
        );
    }
    assert_eq!(
        file_name(3, "https://a.example/x/../y.MP3?token=a.b/c"),
        "salokino-dl-3.mp3"
    );
    assert_eq!(file_name(3, "https://a.example/y"), "salokino-dl-3.bin");
    assert_eq!(file_name(3, "smb://host/share/#1.mkv"), "salokino-dl-3.mkv");
    assert!(is_managed("salokino-dl-3.mp3.part"));
    assert!(!is_managed("salokino-dl-notes.txt"));
}

#[test]
fn a_viewer_manages_only_their_own_downloads() {
    let rt = runtime();
    let fx = Fixture::new(&rt);
    fx.app.manage(Auth::default());
    let item = fx.episode("https://example.org/a.mp3", false);
    let id = add(&fx.conn(), fx.admin, item).unwrap();
    fx.app.state::<Library>().profile.set(fx.viewer);

    let app = fx.app.handle().clone();
    rt.block_on(async {
        assert!(download_cancel(app.clone(), app.state(), id).await.is_err());
        assert!(download_retry(app.clone(), app.state(), id).await.is_err());
        assert!(
            download_remove(app.clone(), app.state(), app.state(), id)
                .await
                .is_err()
        );
        assert!(download_list(app.state()).await.is_ok());
    });
    assert_eq!(fx.job(id).0, "queued");
    assert!(list(&fx.conn(), Some(fx.viewer)).unwrap().is_empty());
    assert_eq!(list(&fx.conn(), None).unwrap()[0].profile, "Alex");
}

/// Needs the Samba fixture and account of `library/smb_source/tests.rs`.
#[test]
#[ignore = "needs a Samba server"]
fn copies_a_file_of_a_share_byte_for_byte() {
    let var = |name| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let shared = std::path::PathBuf::from(var("SALOKINO_SMB_DIR"));
    let original: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(shared.join("download-test.mkv"), &original).unwrap();

    let rt = runtime();
    let fx = Fixture::new(&rt);
    let conn = fx.conn();
    let root = format!("smb://{}/demo", var("SALOKINO_SMB_SERVER"));
    conn.execute(
        "INSERT INTO source (name, path, kind) VALUES ('nas', ?1, 'smb')",
        [&root],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO media_file (source_id, path, kind, size_bytes, modified_at)
         VALUES (?1, 'download-test.mkv', 'video', 300000, 0)",
        [conn.last_insert_rowid()],
    )
    .unwrap();
    let item = MediaRef {
        media_kind: MediaKind::Film,
        media_id: conn.last_insert_rowid(),
    };
    let source: i64 = conn
        .query_row("SELECT id FROM source", [], |r| r.get(0))
        .unwrap();
    let login = SourceCredential {
        username: "demo".into(),
        password: "demo-password".to_owned().into(),
        domain: None,
    };
    credentials::save(&conn, &fx.app.state::<Secrets>(), source, &login).unwrap();
    let id = add(&conn, fx.viewer, item).unwrap();
    fx.run();

    assert_eq!(fx.job(id), ("complete".into(), None));
    let source = list(&conn, Some(fx.viewer)).unwrap()[0]
        .path
        .clone()
        .unwrap();
    let copy = offline_copy(&conn, fx.viewer, &source).unwrap();
    assert_eq!(std::fs::read(copy).unwrap(), original);
    // The original is never touched.
    remove(&conn, &fx.downloads(), id).unwrap();
    let kept = std::fs::read(shared.join("download-test.mkv")).unwrap();
    assert_eq!(kept, original);
    std::fs::remove_file(shared.join("download-test.mkv")).unwrap();
}
