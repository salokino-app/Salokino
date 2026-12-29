//! Extension packages and the local catalogue
//! (`docs/architecture/extension-package.md`). Nothing is written to disk here:
//! the caller receives the two validated files in memory.
use super::Manifest;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::{Cursor, Read},
};
use zip::ZipArchive;

/// The whole ZIP file, headers included.
pub const MAX_PACKAGE_BYTES: u64 = 16 << 20;
/// Both files together, decompressed.
pub const MAX_EXPANDED_BYTES: u64 = 32 << 20;
/// A catalogue is a short list.
pub const MAX_CATALOG_BYTES: u64 = 1 << 20;
const MANIFEST: &str = "manifest.json";
/// The fixed end of a ZIP archive without a comment.
const END_RECORD: usize = 22;

#[derive(Debug)]
pub struct Package {
    pub manifest: Manifest,
    pub manifest_json: Vec<u8>,
    /// The entry module. Whether it loads is for the host to check.
    pub module: Vec<u8>,
    /// Digest of the ZIP bytes these files were read from.
    pub sha256: String,
}

#[derive(Debug, PartialEq)]
pub enum PackageError {
    ChecksumMismatch,
    /// The package or catalogue breaks a rule; the reason is for developers.
    Invalid(String),
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ChecksumMismatch => f.write_str("the checksum differs from the catalogue"),
            Self::Invalid(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for PackageError {}

fn invalid(reason: impl std::fmt::Display) -> PackageError {
    PackageError::Invalid(reason.to_string())
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Reads at most `limit` bytes; more is an error rather than a truncation.
pub fn read_limited(reader: impl Read, limit: u64) -> Result<Vec<u8>, PackageError> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(invalid)?;
    if bytes.len() as u64 > limit {
        return Err(invalid("too large"));
    }
    Ok(bytes)
}

/// Checks the ZIP layout and the manifest, and decompresses its two files.
pub fn read(zip: &[u8]) -> Result<Package, PackageError> {
    if zip.len() as u64 > MAX_PACKAGE_BYTES {
        return Err(invalid("the package is larger than 16 MiB"));
    }
    // The archive library keeps one entry per name, so duplicates are only
    // visible in the count the archive declares. Requiring the end record to
    // be last (no comment) leaves a single place to read it from.
    let end = zip
        .len()
        .checked_sub(END_RECORD)
        .map(|start| &zip[start..])
        .filter(|end| end.starts_with(b"PK\x05\x06") && end[20..] == [0, 0])
        .ok_or_else(|| invalid("not a ZIP file without a comment"))?;
    if u16::from_le_bytes([end[10], end[11]]) != 2 {
        return Err(invalid("a package holds exactly two files"));
    }
    let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(invalid)?;
    if archive.len() != 2 {
        return Err(invalid("duplicate entries"));
    }
    let mut budget = MAX_EXPANDED_BYTES;
    let mut files = Vec::new();
    for index in 0..2 {
        let file = archive.by_index(index).map_err(invalid)?;
        let name = std::str::from_utf8(file.name_raw())
            .map_err(|_| invalid("a file name is not UTF-8"))?
            .to_owned();
        if name.is_empty() || name.contains(['/', '\\', '\0']) || name == "." || name == ".." {
            return Err(invalid(format!("forbidden entry name {name:?}")));
        }
        // Links and other special files carry their type in the Unix mode.
        let regular = file
            .unix_mode()
            .is_none_or(|mode| matches!(mode & 0o170_000, 0 | 0o100_000));
        if !regular || !file.is_file() {
            return Err(invalid(format!("{name} is not a regular file")));
        }
        // Counts what is actually produced, whatever the headers announce.
        let bytes = read_limited(file, budget)?;
        budget -= bytes.len() as u64;
        files.push((name, bytes));
    }
    let manifest_at = files
        .iter()
        .position(|(name, _)| name == MANIFEST)
        .ok_or_else(|| invalid("manifest.json is missing"))?;
    let (_, manifest_json) = files.swap_remove(manifest_at);
    let manifest = Manifest::parse(&manifest_json).map_err(invalid)?;
    let (name, module) = files.pop().expect("two files");
    if name != manifest.entry {
        return Err(invalid("the entry module is missing or not the only file"));
    }
    Ok(Package {
        manifest,
        manifest_json,
        module,
        sha256: sha256(zip),
    })
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogEntry {
    pub file: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub permissions: Vec<String>,
    pub sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    packages: Vec<CatalogEntry>,
}

/// Parses `index.json`.
pub fn read_catalog(json: &[u8]) -> Result<Vec<CatalogEntry>, PackageError> {
    let index: Index = serde_json::from_slice(json).map_err(invalid)?;
    for entry in &index.packages {
        let single = !entry.file.contains(['/', '\\', '\0', ':']) && entry.file.ends_with(".zip");
        let digest = entry.sha256.len() == 64
            && entry
                .sha256
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !single || !digest {
            return Err(invalid(format!("invalid catalogue entry {}", entry.id)));
        }
    }
    Ok(index.packages)
}

/// Reads the package named by a catalogue entry: the digest is checked first,
/// then the copied fields against the manifest.
pub fn read_listed(zip: &[u8], entry: &CatalogEntry) -> Result<Package, PackageError> {
    if sha256(zip) != entry.sha256 {
        return Err(PackageError::ChecksumMismatch);
    }
    let package = read(zip)?;
    let manifest = &package.manifest;
    let listed: HashSet<&str> = entry.permissions.iter().map(String::as_str).collect();
    let requested: HashSet<String> = manifest.permissions.iter().map(|p| p.to_string()).collect();
    if (&entry.id, &entry.name, &entry.version, &entry.description)
        != (
            &manifest.id,
            &manifest.name,
            &manifest.version,
            &manifest.description,
        )
        || listed.len() != requested.len()
        || !requested.iter().all(|p| listed.contains(p.as_str()))
    {
        return Err(invalid("the manifest differs from the catalogue entry"));
    }
    Ok(package)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    const MANIFEST_JSON: &str = r#"{"id":"org.example.demo","name":"Demo","version":"1.0.0",
        "author":"A","description":"D","type":"widget","permissions":["storage"],"entry":"a.wasm"}"#;

    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, bytes) in files {
            writer.start_file(*name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn valid() -> Vec<u8> {
        zip(&[
            ("manifest.json", MANIFEST_JSON.as_bytes()),
            ("a.wasm", b"module"),
        ])
    }

    fn entry(zip: &[u8]) -> CatalogEntry {
        CatalogEntry {
            file: "demo.zip".into(),
            id: "org.example.demo".into(),
            name: "Demo".into(),
            version: "1.0.0".into(),
            description: "D".into(),
            permissions: vec!["storage".into()],
            sha256: sha256(zip),
        }
    }

    fn rejected(zip: &[u8]) -> String {
        match read(zip) {
            Err(PackageError::Invalid(reason)) => reason,
            other => panic!("accepted: {other:?}"),
        }
    }

    #[test]
    fn reads_the_two_files_and_their_digest() {
        let bytes = valid();
        let package = read(&bytes).unwrap();
        assert_eq!(package.manifest.id, "org.example.demo");
        assert_eq!(package.module, b"module");
        assert_eq!(package.sha256, sha256(&bytes));
    }

    #[test]
    fn refuses_unsafe_names_and_other_layouts() {
        let manifest = ("manifest.json", MANIFEST_JSON.as_bytes());
        for name in ["../a.wasm", "/a.wasm", "d/a.wasm", "d\\a.wasm", "A.wasm"] {
            rejected(&zip(&[manifest, (name, b"m")]));
        }
        rejected(&zip(&[manifest]));
        rejected(&zip(&[manifest, ("a.wasm", b"m"), ("extra", b"x")]));
        rejected(&zip(&[("a.wasm", b"m"), ("b.wasm", b"m")]));
        rejected(&zip(&[("manifest.json", b"{}"), ("a.wasm", b"m")]));
        rejected(b"not a zip");
    }

    #[test]
    fn refuses_duplicate_entries() {
        // Writers refuse duplicates, so one is renamed after the fact.
        let mut bytes = zip(&[
            ("manifest.json", MANIFEST_JSON.as_bytes()),
            ("manifest.jsoN", b"other"),
        ]);
        for at in 0..bytes.len() - 13 {
            if &bytes[at..at + 13] == b"manifest.jsoN" {
                bytes[at + 12] = b'n';
            }
        }
        rejected(&bytes);
    }

    #[test]
    fn refuses_links() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("manifest.json", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(MANIFEST_JSON.as_bytes()).unwrap();
        writer
            .add_symlink("a.wasm", "/etc/passwd", SimpleFileOptions::default())
            .unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        assert!(rejected(&bytes).contains("regular"));
    }

    #[test]
    fn stops_at_the_size_limits() {
        // A few kilobytes that expand past the limit.
        let zeroes = vec![0; MAX_EXPANDED_BYTES as usize];
        let bomb = zip(&[
            ("manifest.json", MANIFEST_JSON.as_bytes()),
            ("a.wasm", &zeroes),
        ]);
        assert!(bomb.len() < 100_000);
        assert_eq!(rejected(&bomb), "too large");
        rejected(&vec![0; MAX_PACKAGE_BYTES as usize + 1]);
    }

    #[test]
    fn checks_the_catalogue_digest_and_fields() {
        let bytes = valid();
        read_listed(&bytes, &entry(&bytes)).unwrap();
        let mut wrong = entry(&bytes);
        wrong.sha256 = "0".repeat(64);
        assert_eq!(
            read_listed(&bytes, &wrong).unwrap_err(),
            PackageError::ChecksumMismatch
        );
        let mut wrong = entry(&bytes);
        wrong.permissions.clear();
        assert!(read_listed(&bytes, &wrong).is_err());
    }

    #[test]
    fn refuses_catalogue_paths_and_missing_fields() {
        let json = |file: &str| {
            format!(
                r#"{{"packages":[{{"file":"{file}","id":"a.b","name":"n","version":"1.0.0",
                "description":"d","permissions":[],"sha256":"{}"}}]}}"#,
                "a".repeat(64)
            )
        };
        assert!(read_catalog(json("a.zip").as_bytes()).is_ok());
        for file in ["../a.zip", "/a.zip", "d/a.zip", "c:a.zip", "a.wasm"] {
            assert!(read_catalog(json(file).as_bytes()).is_err(), "{file}");
        }
        assert!(read_catalog(br#"{"packages":[{"file":"a.zip"}]}"#).is_err());
    }
}
