#![forbid(unsafe_code)]
//! Local SQLite persistence for the `hato` mail client.
//!
//! [`MailStore`] wraps a `rusqlite::Connection` configured with WAL
//! journaling and foreign keys, keeps an FTS5 trigram index in sync with the
//! message table, and exposes CRUD for accounts, folders, tags, messages,
//! filter rules, drafts, and application settings.

mod accounts;
mod catalog;
mod convert;
mod drafts;
mod fts;
mod messages;
mod mutate;
mod read_sync;
mod rules;
mod schema;

use std::path::Path;

pub use read_sync::PendingReadChange;

use hato_domain::DomainError;
use rusqlite::Connection;
use thiserror::Error;

/// Errors surfaced by store operations.
#[derive(Debug, Error)]
pub enum StoreError {
    /// Underlying SQLite failure.
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// JSON (de)serialization of a stored column failed.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    /// Domain validation rejected the given value.
    #[error("domain validation failed: {0}")]
    Domain(#[from] DomainError),
    /// Filesystem failure while preparing the database path.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// A referenced record does not exist.
    #[error("record not found: {0}")]
    NotFound(String),
    /// A stored column holds a value the schema does not recognize.
    #[error("corrupt stored value: {0}")]
    CorruptData(String),
}

/// Handle to the local mail database.
///
/// All queries use the same connection; mutations that touch several tables
/// are wrapped in SQLite transactions.
pub struct MailStore {
    pub(crate) conn: Connection,
}

impl MailStore {
    /// Open (or create) the database at `path`.
    ///
    /// Parent directories are created when missing and `:memory:` routes to
    /// [`Self::open_in_memory`].
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if path.as_os_str() == ":memory:" {
            return Self::open_in_memory();
        }
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::from_connection(conn)
    }

    /// Open a transient in-memory database, primarily for tests and snapshots.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory()?;
        Self::from_connection(conn)
    }

    fn from_connection(mut conn: Connection) -> Result<Self, StoreError> {
        schema::configure(&conn)?;
        schema::migrate(&mut conn)?;
        Ok(Self { conn })
    }
}
