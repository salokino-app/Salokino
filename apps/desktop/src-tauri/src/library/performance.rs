//! Scan measurements of ADR-022, run by `scripts/performance/run.mjs`. Ignored
//! by `cargo test`: a timing is not a functional check.
//!
//! Only local work is timed (walk, tags, SQLite). Online enrichment runs after
//! a scan, on its own connection, and is not started here.

use std::{
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use super::{Library, browse, music, scan};
use crate::{parental::Access, profiles::Role};

const RUNS: usize = 5;

fn scan_locally(library: &Library, source: i64) -> (Duration, scan::ScanReport) {
    let mut conn = library.open().unwrap();
    let start = Instant::now();
    let report = scan::scan_source(&mut conn, source, &mut |_| {}).unwrap();
    music::index_source(library, source).unwrap();
    (start.elapsed(), report)
}

/// A library in an empty folder, with the corpus as its only source and an
/// unprotected profile selected last, which the picker then focuses.
fn new_library(data: &Path, corpus: &Path) -> (Library, i64, i64) {
    if data.exists() {
        fs::remove_dir_all(data).unwrap();
    }
    fs::create_dir_all(data).unwrap();
    let library = Library::new(data.join("library.db"));
    let mut conn = library.open().unwrap();
    // The first profile is always the admin.
    crate::profiles::create(&mut conn, "Admin", Role::Admin, Some("1234")).unwrap();
    let (viewer, _) = crate::profiles::create(&mut conn, "Viewer", Role::Viewer, None).unwrap();
    conn.execute(
        "INSERT INTO app_setting (key, value) VALUES ('profile.last_active', ?1)",
        [viewer.id.to_string()],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO source (name, path) VALUES ('Corpus', ?1)",
        [corpus.to_str().unwrap()],
    )
    .unwrap();
    (library, conn.last_insert_rowid(), viewer.id)
}

fn videos_only(root: &Path) -> bool {
    !root.join("Music").exists()
}

/// Up to ten files spread over the corpus, so films, episodes and tracks all
/// take part.
fn ten_files(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .map(Result::unwrap)
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.into_path())
        .collect();
    let step = (files.len() / 10).max(1);
    files = files.into_iter().step_by(step).take(10).collect();
    files
}

/// Gives every film a cached poster, as TMDB enrichment would, so that the
/// interface is measured with artwork to decode.
fn add_posters(library: &Library, picture: &Path) {
    let conn = library.open().unwrap();
    let posters = library.db_path.with_file_name("posters");
    fs::create_dir_all(&posters).unwrap();
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM media_file WHERE kind = 'video'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    for id in ids {
        let name = format!("perf-{id}.jpg");
        fs::copy(picture, posters.join(&name)).unwrap();
        conn.execute(
            "INSERT INTO media_metadata (file_id, tmdb_id, media_type, title, poster_name)
             SELECT id, id, 'movie', 'Title ' || id, ?2 FROM media_file WHERE id = ?1",
            rusqlite::params![id, name],
        )
        .unwrap();
    }
}

fn millis(samples: &[Duration]) -> serde_json::Value {
    let mut ms: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    ms.sort_by(f64::total_cmp);
    serde_json::json!({ "median": ms[ms.len() / 2], "min": ms[0], "max": ms[ms.len() - 1] })
}

#[test]
#[ignore = "performance measurement, see docs/operations/performance.md"]
fn measure_scans() {
    let var = |name: &str| PathBuf::from(env::var_os(name).unwrap_or_else(|| panic!("{name}")));
    let corpus = var("SALOKINO_PERF_CORPUS");
    let data = var("SALOKINO_PERF_DATA");

    let (mut initial, mut unchanged, mut changed, mut listing) = (vec![], vec![], vec![], vec![]);
    let mut total = 0;
    let mut videos = 0;
    for _ in 0..RUNS {
        let (library, source, viewer) = new_library(&data, &corpus);
        let (time, report) = scan_locally(&library, source);
        assert_eq!(report.added, report.total);
        // More than one artist means the tags were read, not the fallbacks.
        let artists: i64 = library
            .open()
            .unwrap()
            .query_row("SELECT count(DISTINCT artist_id) FROM album", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(artists > 1 || videos_only(&corpus));
        total = report.total;
        initial.push(time);

        let (time, report) = scan_locally(&library, source);
        assert_eq!(report.added + report.modified + report.removed, 0);
        unchanged.push(time);

        let originals: Vec<_> = ten_files(&corpus)
            .into_iter()
            .map(|path| {
                let bytes = fs::read(&path).unwrap();
                let modified = fs::metadata(&path).unwrap().modified().unwrap();
                fs::write(&path, [bytes.as_slice(), b"changed"].concat()).unwrap();
                (path, bytes, modified)
            })
            .collect();
        let (time, report) = scan_locally(&library, source);
        assert_eq!(report.modified, originals.len());
        changed.push(time);
        for (path, bytes, modified) in originals {
            fs::write(&path, bytes).unwrap();
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(modified).unwrap();
        }

        let mut conn = library.open().unwrap();
        let access = Access::load(&conn, viewer).unwrap();
        let start = Instant::now();
        let items = browse::browse(
            &mut conn,
            &data.join("posters"),
            browse::BrowseQuery::default(),
            access,
        )
        .unwrap();
        listing.push(start.elapsed());
        videos = items.len();
        assert!(videos > 0, "the listing returned no video");
    }

    // The interface measurements read a library scanned without changes.
    let (library, source, _) = new_library(&data, &corpus);
    scan_locally(&library, source);
    if let Some(picture) = env::var_os("SALOKINO_PERF_POSTER") {
        add_posters(&library, Path::new(&picture));
    }

    let results = serde_json::json!({
        "runs": RUNS,
        "files": total,
        "videos": videos,
        "initialScanMs": millis(&initial),
        "unchangedRescanMs": millis(&unchanged),
        "changedRescanMs": millis(&changed),
        "browseQueryMs": millis(&listing),
    });
    println!("{results}");
    if let Some(out) = env::var_os("SALOKINO_PERF_OUT") {
        fs::write(out, results.to_string()).unwrap();
    }
}
