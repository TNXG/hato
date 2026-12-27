#![forbid(unsafe_code)]

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{AccountId, AccountServerConfig, DomainError, FolderId, TagId};

/// Transport protocol stored in settings only; never shown in everyday UI chrome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtocolKind {
    ImapSmtp,
    Jmap,
    #[default]
    LocalOnly,
}

impl ProtocolKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ImapSmtp => "imap_smtp",
            Self::Jmap => "jmap",
            Self::LocalOnly => "local_only",
        }
    }

    pub const fn is_remote(self) -> bool {
        !matches!(self, Self::LocalOnly)
    }
}

impl fmt::Display for ProtocolKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A configured mail account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: AccountId,
    pub display_name: String,
    pub email: String,
    pub protocol: ProtocolKind,
    pub signature: String,
    #[serde(default)]
    pub server: Option<AccountServerConfig>,
}

impl Account {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.id.is_blank() {
            return Err(DomainError::EmptyField { field: "account.id" });
        }
        if self.display_name.trim().is_empty() {
            return Err(DomainError::EmptyField { field: "account.display_name" });
        }
        EmailAddress::new(None, &self.email).validate()?;
        if let Some(server) = &self.server {
            server.validate()?;
        }
        Ok(())
    }

    /// RFC 5322 style address header using the display name.
    pub fn formatted_address(&self) -> String {
        EmailAddress::new(Some(&self.display_name), &self.email).to_string()
    }
}

/// Visual role of a folder in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderKind {
    Inbox,
    Starred,
    Drafts,
    Sent,
    Archive,
    Trash,
    Junk,
    #[default]
    Custom,
}

impl FolderKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox", Self::Starred => "starred", Self::Drafts => "drafts",
            Self::Sent => "sent", Self::Archive => "archive", Self::Trash => "trash",
            Self::Junk => "junk", Self::Custom => "custom",
        }
    }

    pub const fn is_system(self) -> bool {
        !matches!(self, Self::Custom)
    }
}

impl fmt::Display for FolderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A folder entry shown in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: FolderId,
    pub account_id: Option<AccountId>,
    pub name: String,
    pub kind: FolderKind,
    pub unread_count: u32,
}

impl Folder {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.id.is_blank() {
            return Err(DomainError::EmptyField { field: "folder.id" });
        }
        if self.name.trim().is_empty() {
            return Err(DomainError::EmptyField { field: "folder.name" });
        }
        Ok(())
    }

    pub const fn has_unread(&self) -> bool {
        self.unread_count > 0
    }
}

/// A coloured label that can be attached to messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub id: TagId, pub name: String, pub color_hex: String,
}

impl Tag {
    pub fn new(
        id: impl Into<TagId>,
        name: impl Into<String>,
        color_hex: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let tag = Self { id: id.into(), name: name.into(), color_hex: color_hex.into() };
        tag.validate()?;
        Ok(tag)
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        if self.id.is_blank() {
            return Err(DomainError::EmptyField { field: "tag.id" });
        }
        if self.name.trim().is_empty() {
            return Err(DomainError::EmptyField { field: "tag.name" });
        }
        if !is_hex_color(&self.color_hex) {
            return Err(DomainError::InvalidHexColor(self.color_hex.clone()));
        }
        Ok(())
    }

    /// Convert `#RRGGBB` into `(r, g, b)` channels.
    pub fn rgb(&self) -> Option<(u8, u8, u8)> {
        let hex = self.color_hex.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some((red, green, blue))
    }
}

fn is_hex_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A message participant address with an optional display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailAddress {
    pub name: Option<String>,
    pub address: String,
}

impl EmailAddress {
    /// Build an address, dropping a blank display name.
    pub fn new(name: Option<&str>, address: impl Into<String>) -> Self {
        let name = name.map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned);
        Self { name, address: address.into() }
    }

    /// Best compact label for list rows: display name when present, else address.
    pub fn short_label(&self) -> &str {
        match &self.name {
            Some(name) if !name.trim().is_empty() => name.trim(),
            _ => self.address.trim(),
        }
    }

    /// Validate the bare address shape (`local@domain`, no whitespace).
    pub fn validate(&self) -> Result<(), DomainError> {
        let addr = self.address.trim();
        let mut parts = addr.split('@');
        let local = parts.next().unwrap_or_default();
        let domain = parts.next().unwrap_or_default();
        let valid = addr == self.address
            && !addr.is_empty()
            && !addr.chars().any(char::is_whitespace)
            && !local.is_empty() && !domain.is_empty() && parts.next().is_none()
            && !domain.starts_with('.') && !domain.ends_with('.');
        if valid {
            Ok(())
        } else {
            Err(DomainError::InvalidEmailAddress(self.address.clone()))
        }
    }
}

impl fmt::Display for EmailAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.name {
            Some(name) if !name.trim().is_empty() => {
                write!(f, "{} <{}>", name.trim(), self.address)
            }
            _ => f.write_str(&self.address),
        }
    }
}

