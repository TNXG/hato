#![forbid(unsafe_code)]
//! Encrypted local credential storage for `hato`.
//!
//! Credentials are addressed by [`AccountId`] and stored either in memory
//! ([`MemorySecretStore`]) or in an encrypted, authenticated on-disk vault
//! ([`FileSecretStore`]).

mod crypto;
mod vault;

pub use vault::FileSecretStore;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use hato_domain::AccountId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Credentials for a single mail account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountCredentials {
    /// Username/password or app-password credentials.
    Password(String),
    /// OAuth2 tokens plus optional refresh token and expiry timestamp.
    OAuth2 {
        /// Current access token.
        access_token: String,
        /// Refresh token when the provider issued one.
        refresh_token: Option<String>,
        /// Unix epoch seconds when the access token expires.
        expires_at_epoch: Option<i64>,
    },
}

/// Errors returned by secret storage backends.
#[derive(Debug, Error)]
pub enum SecretError {
    /// Filesystem failure for a specific path.
    #[error("i/o error for {path}: {source}")]
    Io {
        /// Path that failed.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The master key file did not contain exactly 32 bytes.
    #[error("invalid master key length: expected 32 bytes, found {0}")]
    InvalidKeyLength(usize),
    /// Vault framing (magic, length) is invalid.
    #[error("vault is corrupt or truncated")]
    CorruptVault,
    /// Vault authentication tag did not match its contents.
    #[error("vault authentication failed")]
    AuthenticationFailed,
    /// Vault contents could not be serialized or deserialized.
    #[error("vault serialization failed: {0}")]
    Serialize(#[from] serde_json::Error),
    /// An internal mutex was poisoned by a panicking thread.
    #[error("secret store lock poisoned")]
    LockPoisoned,
    /// The operating system random number generator failed.
    #[error("failed to obtain randomness")]
    Randomness,
}

/// Thread-safe credential storage keyed by [`AccountId`].
pub trait SecretStore: Send + Sync {
    /// Returns stored credentials for `account_id`, if any.
    fn get(&self, account_id: &AccountId) -> Result<Option<AccountCredentials>, SecretError>;

    /// Inserts or replaces credentials for `account_id`.
    fn set(&self, account_id: &AccountId, creds: &AccountCredentials) -> Result<(), SecretError>;

    /// Removes credentials for `account_id`; missing entries are not an error.
    fn delete(&self, account_id: &AccountId) -> Result<(), SecretError>;
}

/// In-memory [`SecretStore`] for tests and ephemeral sessions.
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    entries: Mutex<HashMap<AccountId, AccountCredentials>>,
}

impl MemorySecretStore {
    /// Creates an empty in-memory store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for MemorySecretStore {
    fn get(&self, account_id: &AccountId) -> Result<Option<AccountCredentials>, SecretError> {
        let entries = self.entries.lock().map_err(|_| SecretError::LockPoisoned)?;
        Ok(entries.get(account_id).cloned())
    }

    fn set(&self, account_id: &AccountId, creds: &AccountCredentials) -> Result<(), SecretError> {
        let mut entries = self.entries.lock().map_err(|_| SecretError::LockPoisoned)?;
        entries.insert(account_id.clone(), creds.clone());
        Ok(())
    }

    fn delete(&self, account_id: &AccountId) -> Result<(), SecretError> {
        let mut entries = self.entries.lock().map_err(|_| SecretError::LockPoisoned)?;
        entries.remove(account_id);
        Ok(())
    }
}
