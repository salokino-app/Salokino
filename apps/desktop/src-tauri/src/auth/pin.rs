//! PINs and recovery codes, stored only as Argon2id PHC strings (ADR-008).

use argon2::{Algorithm, Argon2, PasswordHash, PasswordHasher, PasswordVerifier, Version};

use super::AuthError;
use crate::secrets::argon2_params;

/// Characters of a recovery code: no `0`/`O` or `1`/`I`. 32 of them, so each
/// random byte maps to one without bias.
const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const CODE_LENGTH: usize = 16;

fn argon2() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, argon2_params())
}

fn hash(secret: &str) -> Result<String, AuthError> {
    argon2()
        .hash_password(secret.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|e| AuthError::Storage(e.to_string()))
}

pub(super) fn verify(secret: &str, stored: &str) -> Result<bool, AuthError> {
    let stored = PasswordHash::new(stored).map_err(|e| AuthError::Storage(e.to_string()))?;
    Ok(argon2().verify_password(secret.as_bytes(), &stored).is_ok())
}

/// Checks the format of a new PIN, four digits, and hashes it.
pub fn hash_new(pin: &str) -> Result<String, AuthError> {
    if pin.len() != 4 || !pin.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AuthError::Invalid("A PIN has 4 digits.".into()));
    }
    hash(pin)
}

/// Upper case without separators, as the code is hashed.
pub(super) fn normalise_code(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// A new recovery code, grouped for reading, and the hash to keep.
pub fn new_recovery_code() -> Result<(String, String), AuthError> {
    let code: String = rand::random::<[u8; CODE_LENGTH]>()
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte % 32)]))
        .collect();
    let hashed = hash(&code)?;
    let grouped = code
        .as_bytes()
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect::<Vec<_>>()
        .join("-");
    Ok((grouped, hashed))
}
