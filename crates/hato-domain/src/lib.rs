#![forbid(unsafe_code)]
//! Shared domain models, identifiers, enums, and errors for the `hato` mail client.
//!
//! Every type here is a plain, serializable value object shared by the store,
//! filter engine, protocol backends, and UI layers. This crate performs no I/O.

pub mod account;
pub mod config;
pub mod connection;
pub mod filter;
pub mod message;

pub use account::{Account, EmailAddress, Folder, FolderKind, ProtocolKind, Tag};
pub use config::{
    AppSettings, Density, DesktopLayout, FilterTab, OAuthSyncPreference, ThemeMode,
};
pub use connection::{
    AccountServerConfig, AuthMethod, ImapConfig, OAuth2Config, ProviderPresetId, SmtpConfig,
    SyncState, TlsMode,
};
pub use filter::{
    ConditionField, ConditionOp, FilterAction, FilterCondition, FilterRule, MatchMode,
};
pub use message::{AttachmentMeta, Draft, MessageDetail, MessageSummary, PgpStatus, RemoteMessageRef};

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

macro_rules! define_id {
    ($( $(#[$meta:meta])* $name:ident ),+ $(,)?) => {
        $(
            $(#[$meta])*
            #[derive(
                Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
            )]
            #[serde(transparent)]
            pub struct $name(pub String);

            impl $name {
                pub fn new(value: impl Into<String>) -> Self {
                    Self(value.into())
                }

                pub fn as_str(&self) -> &str {
                    &self.0
                }

                pub fn into_string(self) -> String {
                    self.0
                }

                /// `true` when the identifier is empty or whitespace only.
                pub fn is_blank(&self) -> bool {
                    self.0.trim().is_empty()
                }
            }

            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str(&self.0)
                }
            }

            impl AsRef<str> for $name {
                fn as_ref(&self) -> &str {
                    &self.0
                }
            }

            impl From<String> for $name {
                fn from(value: String) -> Self {
                    Self(value)
                }
            }

            impl From<&str> for $name {
                fn from(value: &str) -> Self {
                    Self(value.to_owned())
                }
            }
        )+
    };
}

define_id!(
    /// Unique identifier of a configured mail account.
    AccountId,
    /// Unique identifier of a folder (local or account-backed).
    FolderId,
    /// Unique identifier of a single message.
    MessageId,
    /// Identifier shared by all messages in a conversation thread.
    ThreadId,
    /// Unique identifier of a local filter rule.
    RuleId,
    /// Unique identifier of a coloured tag.
    TagId,
);

/// Errors surfaced by domain validation and construction helpers.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    /// A required string field was empty or whitespace only.
    #[error("field '{field}' must not be empty")]
    EmptyField {
        /// Name of the offending field.
        field: &'static str,
    },
    /// An email address does not have a valid `local@domain` shape.
    #[error("invalid email address: {0}")]
    InvalidEmailAddress(String),
    /// A tag color was not formatted as `#RRGGBB`.
    #[error("invalid hex color (expected #RRGGBB): {0}")]
    InvalidHexColor(String),
    /// A single filter condition is malformed.
    #[error("invalid filter condition: {0}")]
    InvalidFilterCondition(String),
    /// A filter rule is missing required parts or contains invalid actions.
    #[error("invalid filter rule: {0}")]
    InvalidFilterRule(String),
    /// A message, attachment, or draft failed validation.
    #[error("invalid message: {0}")]
    InvalidMessage(String),
    /// Application settings contain an out-of-range value.
    #[error("invalid settings: {0}")]
    InvalidSettings(String),
}

