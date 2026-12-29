use std::{fs, path::PathBuf};

use tauri::{Listener, Manager, test::mock_app};

use super::*;
use crate::library::{insert_source, list_media, scan};
use crate::secrets::MemoryKeyring;

struct App {
    dir: tempfile::TempDir,
    app: tauri::App<tauri::test::MockRuntime>,
}

fn app() -> App {
    let dir = tempfile::tempdir().unwrap();
    let app = mock_app();
    app.manage(Library::new(dir.path().join("library.db")));
    app.manage(Secrets::new(
        std::sync::Arc::new(MemoryKeyring::default()),
        dir.path().join("vault.json"),
    ));
    App { dir, app }
}

fn source(app: &App) -> (i64, PathBuf) {
    let root = app.dir.path().join("Films");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("a.mp4"), b"video").unwrap();
    let library = app.app.state::<Library>();
    let mut conn = library.open().unwrap();
    let id = insert_source(&conn, "Disk", root.to_str().unwrap()).unwrap();
    scan::scan_source(&mut conn, id, &mut |_| {}).unwrap();
    (id, root.canonicalize().unwrap())
}

#[test]
fn a_folder_that_goes_and_comes_back_changes_state_and_keeps_the_library() {
    let app = app();
    let (id, root) = source(&app);
    let handle = app.app.handle();
    let library = app.app.state::<Library>();
    let (sent, events) = std::sync::mpsc::channel();
    handle.listen_any(SOURCE_STATE_EVENT, move |e| {
        let _ = sent.send(e.payload().to_owned());
    });

    check(handle, id, None);
    assert_eq!(library.source_state(id), Some(SourceState::Online));
    assert!(events.recv().unwrap().contains("\"online\""));

    let away = app.dir.path().join("unplugged");
    fs::rename(&root, &away).unwrap();
    check(handle, id, None);
    assert_eq!(library.source_state(id), Some(SourceState::Offline));
    assert!(events.recv().unwrap().contains("\"offline\""));
    let file = root.join("a.mp4").display().to_string();
    assert_eq!(
        library.unplayable(handle, &file).unwrap(),
        "The source \"Disk\" is offline."
    );
    // Cached browsing survives.
    assert_eq!(list_media(&library, None).unwrap().len(), 1);

    fs::rename(&away, &root).unwrap();
    check(handle, id, None);
    assert_eq!(library.source_state(id), Some(SourceState::Online));
    assert_eq!(library.unplayable(handle, &file), None);
}

#[test]
fn the_phone_is_told_the_state_of_a_share_and_of_a_folder() {
    let app = app();
    let (folder, root) = source(&app);
    let library = app.app.state::<Library>();
    library
        .open()
        .unwrap()
        .execute(
            "INSERT INTO source (name, path, kind) VALUES ('NAS', 'smb://nas/films', 'smb')",
            [],
        )
        .unwrap();
    let share: i64 = library
        .open()
        .unwrap()
        .query_row("SELECT id FROM source WHERE name = 'NAS'", [], |r| r.get(0))
        .unwrap();
    let statuses = || library.source_status();
    assert_eq!(statuses(), [(folder, "online"), (share, "offline")]);
    library.set_source_state(app.app.handle(), share, SourceState::Refused);
    assert_eq!(statuses()[1].1, "credentials_refused");
    library.set_source_state(app.app.handle(), share, SourceState::ShareNotFound);
    assert_eq!(statuses()[1].1, "share_not_found");
    // A folder is looked at again, whatever was last recorded.
    fs::remove_dir_all(root).unwrap();
    assert_eq!(statuses()[0].1, "offline");
}

#[test]
fn a_moved_file_is_reported_and_the_source_scanned_again() {
    let app = app();
    let (_, root) = source(&app);
    let library = app.app.state::<Library>();
    fs::rename(root.join("a.mp4"), root.join("b.mp4")).unwrap();
    let file = root.join("a.mp4").display().to_string();
    assert_eq!(
        library.unplayable(app.app.handle(), &file).unwrap(),
        "This file was moved or removed."
    );
    for _ in 0..100 {
        if list_media(&library, None).unwrap()[0]
            .path
            .ends_with("b.mp4")
        {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("not scanned again");
}

#[test]
fn a_share_known_to_be_unavailable_is_refused_at_once() {
    let app = app();
    let library = app.app.state::<Library>();
    library
        .open()
        .unwrap()
        .execute(
            "INSERT INTO source (name, kind, path) VALUES ('NAS', 'smb', 'smb://127.0.0.1:9/demo')",
            [],
        )
        .unwrap();
    let file = "smb://127.0.0.1:9/demo/a.mp4";
    // Not known yet: opening it will tell.
    assert_eq!(library.unplayable(app.app.handle(), file), None);
    check(app.app.handle(), 1, None);
    assert_eq!(library.source_state(1), Some(SourceState::Offline));
    assert_eq!(
        library.unplayable(app.app.handle(), file).unwrap(),
        "The source \"NAS\" is offline."
    );
}

#[test]
fn tells_the_states_of_the_share_apart() {
    assert_eq!(SourceState::from(Error::Refused), SourceState::Refused);
    assert_eq!(
        SourceState::from(Error::ShareNotFound),
        SourceState::ShareNotFound
    );
    assert_eq!(SourceState::from(Error::Offline), SourceState::Offline);
}
