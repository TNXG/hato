//! Pure IMAP4rev1/IDLE/QRESYNC command builders and response parser types.

mod codec;
mod response;

pub use response::{
    parse_fetch_line, parse_imap_response_line, parse_select_response, parse_vanished_line,
};

use crate::backend::{ProtoError, SyncCursor};
use codec::{clean_uid_set, fetch_items, format_range, parse_uid_token, safe_tag};

/// Final status word of a tagged IMAP response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImapStatus {
    Ok,
    No,
    Bad,
    Bye,
    PreAuth,
}

/// A single parsed IMAP response line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImapResponse {
    /// Tagged completion response such as `A1 OK SELECT completed`.
    Tagged {
        tag: String,
        status: ImapStatus,
        text: String,
    },
    /// Untagged data line such as `* 12 EXISTS`.
    Untagged(String),
    /// Server continuation request starting with `+`.
    Continuation(String),
}

impl ImapResponse {
    /// `true` for a tagged `OK` response.
    pub fn is_ok(&self) -> bool {
        matches!(
            self,
            Self::Tagged {
                status: ImapStatus::Ok,
                ..
            }
        )
    }

    /// `true` for a tagged `NO` or `BAD` response.
    pub fn is_error(&self) -> bool {
        matches!(
            self,
            Self::Tagged {
                status: ImapStatus::No | ImapStatus::Bad,
                ..
            }
        )
    }

    /// Status word for tagged responses.
    pub fn status(&self) -> Option<ImapStatus> {
        match self {
            Self::Tagged { status, .. } => Some(*status),
            Self::Untagged(_) | Self::Continuation(_) => None,
        }
    }
}

/// QRESYNC selection parameters per RFC 5162.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QResyncParams {
    /// Mailbox UIDVALIDITY known to the client.
    pub uid_validity: u64,
    /// Highest MODSEQ known to the client.
    pub highest_modseq: u64,
    /// Optional compressed set of known UIDs (`1:5,9`).
    pub known_uids: Option<String>,
}

impl QResyncParams {
    /// Build parameters from a synchronization cursor.
    pub fn from_cursor(cursor: &SyncCursor) -> Self {
        Self {
            uid_validity: cursor.uid_validity,
            highest_modseq: cursor.highest_modseq,
            known_uids: None,
        }
    }

    /// Include an explicit set of UIDs the client already has.
    pub fn with_known_uids(mut self, uids: &[u64]) -> Self {
        let set = format_uid_set(uids);
        self.known_uids = (!set.is_empty()).then_some(set);
        self
    }

    /// Render the inner QRESYNC parameter list, e.g. `(1 100 1:5)`.
    pub fn format(&self) -> String {
        match &self.known_uids {
            Some(set) if !set.is_empty() => format!(
                "({} {} {})",
                self.uid_validity,
                self.highest_modseq,
                clean_uid_set(set)
            ),
            _ => format!("({} {})", self.uid_validity, self.highest_modseq),
        }
    }
}

/// Mailbox state parsed from the untagged responses to `SELECT`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImapMailboxStatus {
    pub exists: Option<u32>,
    pub recent: Option<u32>,
    pub unseen: Option<u32>,
    pub uid_validity: Option<u64>,
    pub uid_next: Option<u64>,
    pub highest_modseq: Option<u64>,
    pub flags: Vec<String>,
    pub permanent_flags: Vec<String>,
    pub read_only: bool,
}

/// Metadata extracted from a single `UID FETCH` response line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImapFetchItem {
    pub seq: u32,
    pub uid: Option<u64>,
    pub modseq: Option<u64>,
    pub flags: Vec<String>,
    pub size: Option<u64>,
}

/// Parsed `VANISHED` untagged response from QRESYNC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImapVanished {
    pub earlier: bool,
    pub uids: Vec<u64>,
}

/// Build the conventional `A0001`-style tag for sequence number `seq`.
pub fn imap_tag(seq: u32) -> String {
    format!("A{seq:04}")
}

/// Quote an IMAP string literal, escaping `\` and `"` and neutralizing CR/LF.
pub fn imap_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            '\r' | '\n' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// Build a `LOGIN` command line terminated by CRLF.
pub fn imap_login(tag: &str, username: &str, password: &str) -> String {
    format!(
        "{} LOGIN {} {}\r\n",
        safe_tag(tag),
        imap_quote(username),
        imap_quote(password)
    )
}

/// Build a `SELECT` command line terminated by CRLF.
pub fn imap_select(tag: &str, mailbox: &str) -> String {
    format!("{} SELECT {}\r\n", safe_tag(tag), imap_quote(mailbox))
}

/// Build a `SELECT` command carrying QRESYNC parameters.
pub fn imap_select_qresync(tag: &str, mailbox: &str, params: &QResyncParams) -> String {
    format!(
        "{} SELECT {} (QRESYNC {})\r\n",
        safe_tag(tag),
        imap_quote(mailbox),
        params.format()
    )
}

/// Build a `UID FETCH` command for the supplied UID set and data items.
pub fn imap_uid_fetch(tag: &str, uid_set: &str, items: &[&str]) -> String {
    format!(
        "{} UID FETCH {} ({})\r\n",
        safe_tag(tag),
        clean_uid_set(uid_set),
        fetch_items(items)
    )
}

/// Build a QRESYNC-style `UID FETCH ... (CHANGEDSINCE n VANISHED)` command.
pub fn imap_uid_fetch_changed_since(
    tag: &str,
    uid_set: &str,
    items: &[&str],
    highest_modseq: u64,
) -> String {
    format!(
        "{} UID FETCH {} ({}) (CHANGEDSINCE {} VANISHED)\r\n",
        safe_tag(tag),
        clean_uid_set(uid_set),
        fetch_items(items),
        highest_modseq
    )
}

/// Build an `IDLE` command line terminated by CRLF.
pub fn imap_idle(tag: &str) -> String {
    format!("{} IDLE\r\n", safe_tag(tag))
}

/// Build the untagged `DONE` line that terminates an `IDLE` session.
pub fn imap_done() -> String {
    "DONE\r\n".to_owned()
}

/// Build a `LOGOUT` command line terminated by CRLF.
pub fn imap_logout(tag: &str) -> String {
    format!("{} LOGOUT\r\n", safe_tag(tag))
}

/// Compress a list of UIDs into an IMAP set such as `1:3,5`.
pub fn format_uid_set(uids: &[u64]) -> String {
    if uids.is_empty() {
        return String::new();
    }
    let mut sorted = uids.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut ranges = Vec::new();
    let mut start = sorted[0];
    let mut previous = start;
    for &uid in &sorted[1..] {
        if uid == previous.saturating_add(1) {
            previous = uid;
        } else {
            ranges.push(format_range(start, previous));
            start = uid;
            previous = uid;
        }
    }
    ranges.push(format_range(start, previous));
    ranges.join(",")
}

/// Expand an IMAP UID set (for example `1:3,7`) into explicit UIDs.
pub fn parse_uid_set(value: &str) -> Result<Vec<u64>, ProtoError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ProtoError::InvalidResponse("empty UID set".to_owned()));
    }
    let mut out = Vec::new();
    for part in trimmed.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(ProtoError::InvalidResponse(format!(
                "malformed UID set: {value}"
            )));
        }
        if let Some((start, end)) = part.split_once(':') {
            let start = parse_uid_token(start)?;
            let end = parse_uid_token(end)?;
            if end < start || end - start > 1_000_000 {
                return Err(ProtoError::InvalidResponse(format!(
                    "invalid UID range: {part}"
                )));
            }
            out.extend(start..=end);
        } else {
            out.push(parse_uid_token(part)?);
        }
    }
    Ok(out)
}
