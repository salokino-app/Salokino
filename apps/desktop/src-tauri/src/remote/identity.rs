//! The TV's TLS identity (ADR-006): a random installation name and a
//! self-signed certificate, generated once and kept with its key in a file
//! only the user can read. Phones pin the certificate, so it must not change
//! between launches.

use std::{fs, io::Write, path::Path};

use rand::Rng;
use rcgen::{CertificateParams, DnType, KeyPair};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};
use zeroize::Zeroizing;

/// Ten years, as the pairing contract sets.
const LIFETIME: Duration = Duration::days(3653);

#[derive(Serialize, Deserialize)]
struct Stored {
    name: String,
    certificate: String,
    key: Zeroizing<String>,
}

pub struct Identity {
    /// `salokino-<id>.local`, the TLS name phones verify.
    pub name: String,
    pub certificate: CertificateDer<'static>,
    pub key: PrivateKeyDer<'static>,
}

impl Identity {
    /// SHA-256 of the DER certificate, as 64 hexadecimal digits.
    pub fn fingerprint(&self) -> String {
        hex(&Sha256::digest(&self.certificate))
    }

    /// Reads the identity at `path`, creating it on the first launch. A damaged
    /// file is an error: replacing it silently would break every pairing.
    pub fn load_or_create(path: &Path) -> Result<Self, String> {
        let stored = match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&Zeroizing::new(text))
                .map_err(|_| format!("{} is damaged.", path.display()))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let stored = generate()?;
                save(path, &stored)?;
                stored
            }
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        let damaged = |_| format!("{} is damaged.", path.display());
        Ok(Self {
            certificate: CertificateDer::from_pem_slice(stored.certificate.as_bytes())
                .map_err(damaged)?,
            key: PrivateKeyDer::from_pem_slice(stored.key.as_bytes()).map_err(damaged)?,
            name: stored.name,
        })
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn generate() -> Result<Stored, String> {
    let mut id = [0; 4];
    rand::rng().fill_bytes(&mut id);
    let name = format!("salokino-{}.local", hex(&id));
    let error = |e: rcgen::Error| format!("The certificate could not be created: {e}");
    let key = KeyPair::generate().map_err(error)?;
    let mut params = CertificateParams::new(vec![name.clone()]).map_err(error)?;
    params.distinguished_name.push(DnType::CommonName, &name);
    let now = OffsetDateTime::now_utc();
    // A phone whose clock is a little behind must still accept it.
    params.not_before = now - Duration::days(1);
    params.not_after = now + LIFETIME;
    Ok(Stored {
        certificate: params.self_signed(&key).map_err(error)?.pem(),
        key: Zeroizing::new(key.serialize_pem()),
        name,
    })
}

/// Writes the file whole or not at all, readable by its owner only.
fn save(path: &Path, stored: &Stored) -> Result<(), String> {
    let text = Zeroizing::new(serde_json::to_string(stored).map_err(|e| e.to_string())?);
    let temporary = path.with_extension("tmp");
    let write = || -> std::io::Result<()> {
        let _ = fs::remove_file(&temporary);
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        // Windows: the app data folder is already private to the user.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_same_identity_and_protects_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("identity.json");
        let first = Identity::load_or_create(&path).unwrap();
        let second = Identity::load_or_create(&path).unwrap();
        assert_eq!(first.fingerprint(), second.fingerprint());
        assert_eq!(first.fingerprint().len(), 64);
        assert_eq!(first.name, second.name);
        assert!(first.name.starts_with("salokino-") && first.name.ends_with(".local"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::write(&path, "{}").unwrap();
        assert!(Identity::load_or_create(&path).is_err());
    }
}
