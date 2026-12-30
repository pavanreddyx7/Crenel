use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::Argon2;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zeroize::Zeroizing;

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("Encryption error")]
    Crypto,
    #[error("Invalid vault envelope")]
    Corrupt,
}

#[derive(Debug, Serialize, Deserialize)]
struct VaultEnvelope {
    version: u8,
    salt_b64: String,
    nonce_b64: String,
    ciphertext_b64: String,
}

/// Encrypted local secret vault backed by Argon2id + AES-256-GCM.
///
/// The per-machine master key lives in a `0600` file (or future OS keyring entry)
/// separate from `vault.enc`. No API key is ever written to disk in plaintext,
/// SQLite, or logs; returned values are wrapped in `Zeroizing<String>`.
pub struct SecretVault {
    vault_path: PathBuf,
    key_path: PathBuf,
    lock: Mutex<()>,
}

impl SecretVault {
    pub fn open(config_dir: impl AsRef<Path>) -> Result<Self, VaultError> {
        let dir = config_dir.as_ref();
        fs::create_dir_all(dir)?;
        let vault = Self {
            vault_path: dir.join("vault.enc"),
            key_path: dir.join(".vault.master"),
            lock: Mutex::new(()),
        };
        vault.ensure_master_key()?;
        Ok(vault)
    }

    fn ensure_master_key(&self) -> Result<Zeroizing<Vec<u8>>, VaultError> {
        if self.key_path.exists() {
            let raw = fs::read_to_string(&self.key_path)?;
            let decoded = B64.decode(raw.trim()).map_err(|_| VaultError::Corrupt)?;
            if decoded.len() != 32 {
                return Err(VaultError::Corrupt);
            }
            return Ok(Zeroizing::new(decoded));
        }

        let mut key = Zeroizing::new(vec![0u8; 32]);
        rand::thread_rng().fill_bytes(&mut key);
        fs::write(&self.key_path, B64.encode(&*key))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.key_path, fs::Permissions::from_mode(0o600));
        }
        Ok(key)
    }

    fn derive_aes_key(master: &[u8], salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, VaultError> {
        let mut out = Zeroizing::new([0u8; 32]);
        Argon2::default()
            .hash_password_into(master, salt, &mut *out)
            .map_err(|_| VaultError::Crypto)?;
        Ok(out)
    }

    fn load_map(&self) -> Result<HashMap<String, String>, VaultError> {
        if !self.vault_path.exists() {
            return Ok(HashMap::new());
        }
        let raw = fs::read_to_string(&self.vault_path)?;
        let env: VaultEnvelope = serde_json::from_str(&raw)?;
        if env.version != 1 {
            return Err(VaultError::Corrupt);
        }
        let salt = B64.decode(env.salt_b64).map_err(|_| VaultError::Corrupt)?;
        let nonce_bytes = B64.decode(env.nonce_b64).map_err(|_| VaultError::Corrupt)?;
        let ciphertext = B64.decode(env.ciphertext_b64).map_err(|_| VaultError::Corrupt)?;
        if nonce_bytes.len() != 12 {
            return Err(VaultError::Corrupt);
        }
        let master = self.ensure_master_key()?;
        let derived = Self::derive_aes_key(&master, &salt)?;
        let cipher = Aes256Gcm::new_from_slice(&*derived).map_err(|_| VaultError::Crypto)?;
        let plaintext = Zeroizing::new(
            cipher
                .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext.as_ref())
                .map_err(|_| VaultError::Crypto)?,
        );
        let map: HashMap<String, String> = serde_json::from_slice(&plaintext)?;
        Ok(map)
    }

    fn save_map(&self, map: &HashMap<String, String>) -> Result<(), VaultError> {
        let mut salt = [0u8; 16];
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut salt);
        rand::thread_rng().fill_bytes(&mut nonce_bytes);

        let master = self.ensure_master_key()?;
        let derived = Self::derive_aes_key(&master, &salt)?;
        let cipher = Aes256Gcm::new_from_slice(&*derived).map_err(|_| VaultError::Crypto)?;
        let plaintext = Zeroizing::new(serde_json::to_vec(map)?);
        let ciphertext = cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), plaintext.as_ref())
            .map_err(|_| VaultError::Crypto)?;

        let env = VaultEnvelope {
            version: 1,
            salt_b64: B64.encode(salt),
            nonce_b64: B64.encode(nonce_bytes),
            ciphertext_b64: B64.encode(ciphertext),
        };
        let serialized = serde_json::to_string_pretty(&env)?;
        let tmp_path = self.vault_path.with_extension("enc.tmp");
        fs::write(&tmp_path, serialized)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
        }
        fs::rename(&tmp_path, &self.vault_path)?;
        Ok(())
    }

    pub fn set(&self, name: &str, secret: &str) -> Result<(), VaultError> {
        let _guard = self.lock.lock().expect("vault lock");
        let mut map = self.load_map()?;
        map.insert(name.to_string(), secret.trim().to_string());
        self.save_map(&map)
    }

    pub fn get(&self, name: &str) -> Result<Option<Zeroizing<String>>, VaultError> {
        let _guard = self.lock.lock().expect("vault lock");
        let map = self.load_map()?;
        Ok(map.get(name).map(|v| Zeroizing::new(v.clone())))
    }

    pub fn delete(&self, name: &str) -> Result<bool, VaultError> {
        let _guard = self.lock.lock().expect("vault lock");
        let mut map = self.load_map()?;
        let removed = map.remove(name).is_some();
        if removed {
            self.save_map(&map)?;
        }
        Ok(removed)
    }

    pub fn exists(&self, name: &str) -> Result<bool, VaultError> {
        Ok(self.get(name)?.is_some())
    }
}

/// Returns a safe masked preview like `sk-...8a2f` without exposing the key.
pub fn mask_secret(secret: &str) -> String {
    let trimmed = secret.trim();
    if trimmed.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = trimmed.chars().take(4).collect();
    let suffix: String = trimmed
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{prefix}...{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_encrypts_at_rest_and_round_trips() {
        let dir = std::env::temp_dir().join(format!("crenel-vault-test-{}", rand::random::<u64>()));
        let vault = SecretVault::open(&dir).expect("open vault");
        let secret = "sk-proj-SUPER_SECRET_TEST_VALUE_123456";
        vault.set("provider.openai.api_key", secret).expect("set");

        // Verify disk file does NOT contain plaintext secret!
        let on_disk = fs::read_to_string(dir.join("vault.enc")).expect("read enc");
        assert!(!on_disk.contains(secret));
        assert!(!on_disk.contains("SUPER_SECRET"));

        let got = vault.get("provider.openai.api_key").expect("get").unwrap();
        assert_eq!(&*got, secret);
        assert_eq!(mask_secret(secret), "sk-p...3456");

        assert!(vault.delete("provider.openai.api_key").expect("delete"));
        assert!(vault.get("provider.openai.api_key").expect("get").is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
