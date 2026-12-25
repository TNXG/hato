//! Encrypted, authenticated on-disk vault (`hato.vault`) and master key (`hato.key`).

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Mutex;

use base64::Engine;
use hato_domain::AccountId;
use rand::rngs::OsRng;
use rand::RngCore;

use crate::crypto;
use crate::{AccountCredentials, SecretError, SecretStore};

const KEY_FILE: &str = "hato.key";
const VAULT_FILE: &str = "hato.vault";
const MASTER_KEY_LEN: usize = 32;

/// Persistent [`SecretStore`] backed by an encrypted vault file in a directory.
#[derive(Debug)]
pub struct FileSecretStore {
    dir: std::path::PathBuf,
    key: [u8; MASTER_KEY_LEN],
    state: Mutex<BTreeMap<AccountId, AccountCredentials>>,
}

impl FileSecretStore {
    /// Opens or initializes the vault in `dir`.
    ///
    /// Creates a 32-byte random master key (`hato.key`) when absent, then loads
    /// and authenticates the encrypted vault (`hato.vault`) when present.
    pub fn open(dir: &Path) -> Result<Self, SecretError> {
        fs::create_dir_all(dir).map_err(|source| SecretError::Io {
            path: dir.to_path_buf(),
            source,
        })?;

        let key_path = dir.join(KEY_FILE);
        let vault_path = dir.join(VAULT_FILE);
        let key = load_or_create_key(&key_path)?;

        let vault_exists = vault_path.exists();
        let entries = if vault_exists {
            let raw = read_file(&vault_path)?;
            let plaintext = crypto::decrypt(&key, &raw)?;
            restrict_permissions(&vault_path)?;
            serde_json::from_slice(&plaintext)?
        } else {
            BTreeMap::new()
        };

        let store = Self {
            dir: dir.to_path_buf(),
            key,
            state: Mutex::new(entries),
        };
        if !vault_exists {
            store.persist(&BTreeMap::new())?;
        }
        Ok(store)
    }

    fn persist(
        &self,
        entries: &BTreeMap<AccountId, AccountCredentials>,
    ) -> Result<(), SecretError> {
        let plaintext = serde_json::to_vec(entries)?;
        let blob = crypto::encrypt(&self.key, &plaintext)?;
        atomic_write(&self.dir.join(VAULT_FILE), &blob)
    }
}

impl SecretStore for FileSecretStore {
    fn get(&self, account_id: &AccountId) -> Result<Option<AccountCredentials>, SecretError> {
        let entries = self.state.lock().map_err(|_| SecretError::LockPoisoned)?;
        Ok(entries.get(account_id).cloned())
    }

    fn set(&self, account_id: &AccountId, creds: &AccountCredentials) -> Result<(), SecretError> {
        let mut entries = self.state.lock().map_err(|_| SecretError::LockPoisoned)?;
        let mut next = entries.clone();
        next.insert(account_id.clone(), creds.clone());
        self.persist(&next)?;
        *entries = next;
        Ok(())
    }

    fn delete(&self, account_id: &AccountId) -> Result<(), SecretError> {
        let mut entries = self.state.lock().map_err(|_| SecretError::LockPoisoned)?;
        if !entries.contains_key(account_id) {
            return Ok(());
        }
        let mut next = entries.clone();
        next.remove(account_id);
        self.persist(&next)?;
        *entries = next;
        Ok(())
    }
}

fn load_or_create_key(path: &Path) -> Result<[u8; MASTER_KEY_LEN], SecretError> {
    if path.exists() {
        let bytes = read_file(path)?;
        let key: [u8; MASTER_KEY_LEN] = bytes
            .as_slice()
            .try_into()
            .map_err(|_| SecretError::InvalidKeyLength(bytes.len()))?;
        restrict_permissions(path)?;
        return Ok(key);
    }

    let mut key = [0u8; MASTER_KEY_LEN];
    OsRng
        .try_fill_bytes(&mut key)
        .map_err(|_| SecretError::Randomness)?;
    atomic_write(path, &key)?;
    Ok(key)
}

fn read_file(path: &Path) -> Result<Vec<u8>, SecretError> {
    fs::read(path).map_err(|source| SecretError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn atomic_write(path: &Path, contents: &[u8]) -> Result<(), SecretError> {
    let parent = path.parent().ok_or_else(|| SecretError::Io {
        path: path.to_path_buf(),
        source: io::Error::new(io::ErrorKind::InvalidInput, "path has no parent directory"),
    })?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("vault");
    let mut suffix = [0u8; 12];
    OsRng
        .try_fill_bytes(&mut suffix)
        .map_err(|_| SecretError::Randomness)?;
    let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(suffix);
    let temp = parent.join(format!(".{name}.tmp.{encoded}"));

    let result = (|| -> io::Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        set_owner_only(&temp)?;
        fs::rename(&temp, path)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|source| SecretError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn restrict_permissions(path: &Path) -> Result<(), SecretError> {
    set_owner_only(path).map_err(|source| SecretError::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(unix)]
fn set_owner_only(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_owner_only(_path: &Path) -> io::Result<()> {
    Ok(())
}
