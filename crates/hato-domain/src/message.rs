#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::{AccountId, DomainError, EmailAddress, FolderId, MessageId, TagId, ThreadId};

/// PGP status attached to a message.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PgpStatus {
    #[default]
    None,
    Verified { key_id: String },
    Unverified,
    Encrypted,
}

impl PgpStatus {
    pub const fn is_encrypted(&self) -> bool {
        matches!(self, Self::Encrypted)
    }

    pub const fn is_verified(&self) -> bool {
        matches!(self, Self::Verified { .. })
    }
}

/// Server coordinates encoded in a downloaded message's local id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RemoteMessageRef<'a> {
    Gmail(&'a str),
    Graph(&'a str),
    Imap { account: &'a str, mailbox: &'a str, uid_validity: u64, uid: u64 },
}

impl<'a> RemoteMessageRef<'a> {
    /// Resolve a downloaded message without treating local imports or sent copies as remote.
    pub fn from_id(id: &'a MessageId) -> Option<Self> {
        let id = id.as_str();
        if let Some(remote) = id.strip_prefix("gmail:") {
            return (!remote.is_empty()).then_some(Self::Gmail(remote));
        }
        if let Some(stamped) = id.strip_prefix("gmail-folder:") {
            let (_, remote) = take_sized_component(stamped)?;
            return (!remote.is_empty()).then_some(Self::Gmail(remote));
        }
        if let Some(remote) = id.strip_prefix("graph:") {
            return (!remote.is_empty()).then_some(Self::Graph(remote));
        }
        let (account, tail) = take_sized_component(id.strip_prefix("imap:")?)?;
        let (mailbox, tail) = take_sized_component(tail)?;
        let (uid_validity, uid) = tail.split_once(':')?;
        let uid_validity = uid_validity.parse().ok()?;
        let uid = uid.parse().ok()?;
        (uid_validity != 0 && uid != 0).then_some(Self::Imap { account, mailbox, uid_validity, uid })
    }
}

fn take_sized_component(encoded: &str) -> Option<(&str, &str)> {
    let (len, tail) = encoded.split_once(':')?;
    let len = len.parse::<usize>().ok()?;
    let field = tail.get(..len)?;
    let rest = tail.get(len..)?.strip_prefix(':')?;
    (!field.is_empty()).then_some((field, rest))
}

/// Lightweight attachment metadata shown in lists and the reader header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentMeta {
    pub id: String, pub filename: String, pub mime_type: String, pub size_bytes: u64,
}

impl AttachmentMeta {
    pub fn validate(&self) -> Result<(), DomainError> {
        for (field, value) in [
            ("attachment.id", self.id.as_str()),
            ("attachment.filename", self.filename.as_str()),
            ("attachment.mime_type", self.mime_type.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        Ok(())
    }

    /// File extension without the leading dot, if the filename has one.
    pub fn extension(&self) -> Option<&str> {
        let (stem, ext) = self.filename.rsplit_once('.')?;
        (!stem.is_empty() && !ext.is_empty()).then_some(ext)
    }
}

/// Row model for message lists and tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageSummary {
    pub id: MessageId, pub thread_id: ThreadId, pub account_id: AccountId, pub folder_id: FolderId,
    pub from: EmailAddress, pub to: Vec<EmailAddress>, pub cc: Vec<EmailAddress>,
    pub subject: String, pub snippet: String, pub sent_at_epoch: i64, pub display_time: String,
    pub size_bytes: u64, pub is_read: bool, pub is_starred: bool, pub has_attachments: bool,
    pub thread_count: u32, pub tags: Vec<TagId>, pub pgp: PgpStatus,
}

impl MessageSummary {
    pub fn validate(&self) -> Result<(), DomainError> {
        for (field, id) in [
            ("message.id", self.id.as_str()),
            ("message.thread_id", self.thread_id.as_str()),
            ("message.account_id", self.account_id.as_str()),
            ("message.folder_id", self.folder_id.as_str()),
        ] {
            if id.trim().is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        self.from.validate().map_err(|_| {
            DomainError::InvalidMessage(format!("invalid from address: {}", self.from.address))
        })?;
        for addr in self.to.iter().chain(&self.cc) {
            addr.validate().map_err(|_| {
                DomainError::InvalidMessage(format!("invalid recipient address: {}", addr.address))
            })?;
        }
        if self.thread_count == 0 {
            return Err(DomainError::InvalidMessage("thread_count must be at least 1".to_owned()));
        }
        Ok(())
    }

    pub const fn is_unread(&self) -> bool {
        !self.is_read
    }

    pub const fn is_threaded(&self) -> bool {
        self.thread_count > 1
    }

    pub fn has_tag(&self, tag_id: &TagId) -> bool {
        self.tags.contains(tag_id)
    }
}

/// Full message payload used by the reading pane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageDetail {
    pub summary: MessageSummary, pub body_text: String, pub body_html: Option<String>,
    pub headers: Vec<(String, String)>, pub attachments: Vec<AttachmentMeta>,
    pub blocked_remote_images: u32, pub quoted_history_count: u32,
    pub quoted_preview: Option<String>,
}

impl MessageDetail {
    pub fn validate(&self) -> Result<(), DomainError> {
        self.summary.validate()?;
        for attachment in &self.attachments {
            attachment.validate()?;
        }
        if self.quoted_history_count > 0
            && self.quoted_preview.as_deref().is_none_or(|preview| preview.trim().is_empty()) {
            return Err(DomainError::InvalidMessage(
                "quoted_preview is required when quoted_history_count > 0".to_owned(),
            ));
        }
        Ok(())
    }

    /// Text to render in the reading pane, falling back to the list snippet.
    pub fn reader_text(&self) -> &str {
        if self.body_text.trim().is_empty() {
            self.summary.snippet.as_str()
        } else {
            self.body_text.as_str()
        }
    }

    /// Case-insensitive header lookup preserving the first matching value.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// An editable message draft, including quoted original and PGP switches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub id: String, pub account_id: AccountId, pub in_reply_to: Option<MessageId>,
    pub to: Vec<EmailAddress>, pub cc: Vec<EmailAddress>, pub bcc: Vec<EmailAddress>,
    pub subject: String, pub body_markdown: String, pub quoted_original: Option<String>,
    pub pgp_encrypt: bool, pub pgp_sign: bool, pub attachments: Vec<AttachmentMeta>,
}

impl Draft {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.id.trim().is_empty() {
            return Err(DomainError::EmptyField { field: "draft.id" });
        }
        if self.account_id.is_blank() {
            return Err(DomainError::EmptyField { field: "draft.account_id" });
        }
        for addr in self.to.iter().chain(&self.cc).chain(&self.bcc) {
            addr.validate().map_err(|_| {
                DomainError::InvalidMessage(format!("invalid draft recipient: {}", addr.address))
            })?;
        }
        for attachment in &self.attachments {
            attachment.validate()?;
        }
        Ok(())
    }

    pub fn recipient_count(&self) -> usize {
        self.to.len() + self.cc.len() + self.bcc.len()
    }

    /// Structural validation plus the requirements for sending.
    pub fn validate_for_send(&self) -> Result<(), DomainError> {
        self.validate()?;
        if self.recipient_count() == 0 {
            return Err(DomainError::InvalidMessage("draft has no recipients".to_owned()));
        }
        if self.body_markdown.trim().is_empty() && self.attachments.is_empty() {
            return Err(DomainError::InvalidMessage(
                "draft has neither body text nor attachments".to_owned(),
            ));
        }
        Ok(())
    }
}

