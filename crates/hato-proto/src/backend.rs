//! Shared protocol backend contract: sync cursors, delta batches, errors, and
//! the [`MailBackend`] trait implemented by remote and local backends.

use hato_domain::{MessageDetail, MessageId};
use thiserror::Error;

/// Opaque incremental synchronization position returned by a backend.
///
/// `uid_validity` identifies the server mailbox generation, `last_uid` is the
/// highest UID already delivered, and `highest_modseq` is the highest
/// CONDSTORE/QRESYNC modification sequence observed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncCursor {
    /// Mailbox generation; a change forces a full resynchronization.
    pub uid_validity: u64,
    /// Highest UID already present in the local store.
    pub last_uid: u64,
    /// Highest modification sequence already present locally.
    pub highest_modseq: u64,
}

impl SyncCursor {
    /// Construct a cursor from explicit components.
    pub const fn new(uid_validity: u64, last_uid: u64, highest_modseq: u64) -> Self {
        Self {
            uid_validity,
            last_uid,
            highest_modseq,
        }
    }

    /// The cursor used before any synchronization has happened.
    pub const fn initial() -> Self {
        Self::new(0, 0, 0)
    }

    /// `true` when this cursor carries no prior state.
    pub const fn is_initial(&self) -> bool {
        self.uid_validity == 0 && self.last_uid == 0 && self.highest_modseq == 0
    }
}

/// Collection of changes produced by a single [`MailBackend::sync_delta`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaBatch {
    /// New or changed messages, in backend delivery order.
    pub added: Vec<MessageDetail>,
    /// Identifiers of messages that vanished since the supplied cursor.
    pub removed: Vec<MessageId>,
    /// Cursor to pass to the next synchronization.
    pub next_cursor: SyncCursor,
}

impl DeltaBatch {
    /// Construct a delta batch.
    pub fn new(added: Vec<MessageDetail>, removed: Vec<MessageId>, next_cursor: SyncCursor) -> Self {
        Self {
            added,
            removed,
            next_cursor,
        }
    }

    /// `true` when neither additions nor removals were reported.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }
}

/// Errors surfaced by protocol backends and framing helpers.
#[derive(Debug, Error)]
pub enum ProtoError {
    /// Filesystem or network I/O failure.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// MIME decoding or parsing failure.
    #[error("MIME error: {0}")]
    Mime(#[from] hato_mime::MimeError),
    /// An email address failed validation before being placed on the wire.
    #[error("invalid email address: {0}")]
    InvalidAddress(String),
    /// Backend-specific input was rejected.
    #[error("invalid backend input: {0}")]
    InvalidInput(String),
    /// A protocol response line could not be parsed.
    #[error("malformed protocol response: {0}")]
    InvalidResponse(String),
    /// TLS configuration, certificate, or handshake failure.
    #[error("TLS error: {0}")]
    Tls(String),
    /// SASL/IMAP/SMTP authentication was rejected.
    #[error("authentication failed: {0}")]
    Auth(String),
    /// OAuth2 authorization or token exchange failure.
    #[error("OAuth2 error: {0}")]
    OAuth(String),
}

/// Convenience result alias used across the protocol crate.
pub type ProtoResult<T> = Result<T, ProtoError>;

/// Synchronization and submission surface implemented by every mail backend.
pub trait MailBackend: Send + Sync {
    /// Return messages added or removed relative to `cursor`.
    fn sync_delta(&self, cursor: &SyncCursor) -> ProtoResult<DeltaBatch>;

    /// Persist or transmit an already-built RFC 5322 message.
    ///
    /// Returns the backend-assigned message identifier for the accepted
    /// message. Invalid addresses or an empty message are rejected without
    /// touching the network or filesystem.
    fn send_raw_message(
        &self,
        from: &str,
        recipients: &[String],
        raw_rfc5322: &str,
    ) -> ProtoResult<String>;
}
