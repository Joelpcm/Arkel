//! Random identifiers, token hashes and encryption of stored secrets.

use crate::error::{Error, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, aead::Aead};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::Path};

pub fn random_bytes<const N: usize>() -> [u8; N] {
    rand::random::<[u8; N]>()
}

/// A short id, safe in file and container names.
pub fn new_id() -> String {
    hex::encode(random_bytes::<6>())
}

pub fn new_token() -> String {
    hex::encode(random_bytes::<32>())
}

/// A password made only of characters that ARK accepts everywhere.
pub fn new_password() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789";
    // 56 symbols: rejecting bytes from 224 up keeps the choice uniform.
    let mut out = String::new();
    while out.len() < 20 {
        let [byte] = random_bytes::<1>();
        if byte < 224 {
            out.push(ALPHABET[byte as usize % ALPHABET.len()] as char);
        }
    }
    out
}

pub fn sha256_hex(data: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(data.as_ref()))
}

/// Encrypts secrets such as webhook addresses before they reach the database.
#[derive(Clone)]
pub struct Vault(ChaCha20Poly1305);

impl Vault {
    /// Load the key, creating it the first time.
    pub fn open(path: &Path) -> Result<Self> {
        let key = match fs::read(path) {
            Ok(key) => key,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let key = random_bytes::<32>().to_vec();
                fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?.write_all(&key)?;
                key
            }
            Err(error) => return Err(error.into()),
        };
        let cipher = ChaCha20Poly1305::new_from_slice(&key)
            .map_err(|_| Error::internal(format!("{} is not a valid key", path.display())))?;
        Ok(Self(cipher))
    }

    pub fn seal(&self, plain: &str) -> Result<String> {
        let nonce = random_bytes::<12>();
        let sealed = self
            .0
            .encrypt(&nonce.into(), plain.as_bytes())
            .map_err(|_| Error::internal("could not encrypt a secret"))?;
        Ok(STANDARD.encode([nonce.as_slice(), &sealed].concat()))
    }

    pub fn unseal(&self, sealed: &str) -> Result<String> {
        let broken = || Error::internal("a stored secret cannot be decrypted; was secret.key replaced?");
        let raw = STANDARD.decode(sealed).map_err(|_| broken())?;
        let (nonce, body) = raw.split_at_checked(12).ok_or_else(broken)?;
        let nonce: [u8; 12] = nonce.try_into().map_err(|_| broken())?;
        let plain = self.0.decrypt(&nonce.into(), body).map_err(|_| broken())?;
        String::from_utf8(plain).map_err(|_| broken())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn vault_round_trips_and_detects_tampering() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret.key");
        let sealed = Vault::open(&path).unwrap().seal("https://example.test/hook").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        let vault = Vault::open(&path).unwrap();
        assert_eq!(vault.unseal(&sealed).unwrap(), "https://example.test/hook");
        let mut raw = STANDARD.decode(&sealed).unwrap();
        *raw.last_mut().unwrap() ^= 1;
        assert!(vault.unseal(&STANDARD.encode(raw)).is_err());
    }

    #[test]
    fn passwords_are_long_and_simple() {
        let password = new_password();
        assert_eq!(password.len(), 20);
        assert!(password.chars().all(|c| c.is_ascii_alphanumeric()));
    }
}
