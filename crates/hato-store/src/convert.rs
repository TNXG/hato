use hato_domain::{
    EmailAddress, FolderKind, MessageSummary, PgpStatus, ProtocolKind, TagId,
};
use rusqlite::Row;

use crate::StoreError;

/// Column list matching [`row_to_summary`]. Alias `m` must refer to `messages`.
pub(crate) const MESSAGE_COLUMNS: &str = "m.id, m.thread_id, m.account_id, m.folder_id, \
    m.from_name, m.from_address, m.to_json, m.cc_json, m.subject, m.snippet, \
    m.sent_at_epoch, m.display_time, m.size_bytes, m.is_read, m.is_starred, \
    m.has_attachments, m.thread_count, m.pgp_kind, m.pgp_key_id, \
    COALESCE((SELECT group_concat(mt.tag_id, ',' ORDER BY mt.position ASC, mt.rowid ASC) \
    FROM message_tags mt WHERE mt.message_id = m.id), '')";

pub(crate) fn parse_protocol(value: &str) -> Result<ProtocolKind, StoreError> {
    match value {
        "imap_smtp" => Ok(ProtocolKind::ImapSmtp),
        "jmap" => Ok(ProtocolKind::Jmap),
        "local_only" => Ok(ProtocolKind::LocalOnly),
        other => Err(StoreError::CorruptData(format!(
            "unknown protocol '{other}'"
        ))),
    }
}

pub(crate) fn parse_folder_kind(value: &str) -> Result<FolderKind, StoreError> {
    for kind in [
        FolderKind::Inbox,
        FolderKind::Starred,
        FolderKind::Drafts,
        FolderKind::Sent,
        FolderKind::Archive,
        FolderKind::Trash,
        FolderKind::Junk,
        FolderKind::Custom,
    ] {
        if kind.as_str() == value {
            return Ok(kind);
        }
    }
    Err(StoreError::CorruptData(format!(
        "unknown folder kind '{value}'"
    )))
}

pub(crate) fn pgp_parts(pgp: &PgpStatus) -> (&'static str, Option<String>) {
    match pgp {
        PgpStatus::None => ("none", None),
        PgpStatus::Verified { key_id } => ("verified", Some(key_id.clone())),
        PgpStatus::Unverified => ("unverified", None),
        PgpStatus::Encrypted => ("encrypted", None),
    }
}

pub(crate) fn parse_pgp(kind: &str, key_id: Option<String>) -> Result<PgpStatus, StoreError> {
    match kind {
        "none" => Ok(PgpStatus::None),
        "verified" => Ok(PgpStatus::Verified {
            key_id: key_id.unwrap_or_default(),
        }),
        "unverified" => Ok(PgpStatus::Unverified),
        "encrypted" => Ok(PgpStatus::Encrypted),
        other => Err(StoreError::CorruptData(format!(
            "unknown pgp status '{other}'"
        ))),
    }
}

pub(crate) fn encode_addresses(list: &[EmailAddress]) -> Result<String, StoreError> {
    Ok(serde_json::to_string(list)?)
}

pub(crate) fn decode_addresses(raw: &str) -> Result<Vec<EmailAddress>, StoreError> {
    Ok(serde_json::from_str(raw)?)
}

pub(crate) fn sender_text(address: &EmailAddress) -> String {
    match &address.name {
        Some(name) if !name.trim().is_empty() => format!("{name} {}", address.address),
        _ => address.address.clone(),
    }
}

pub(crate) fn recipient_text(to: &[EmailAddress], cc: &[EmailAddress]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for address in to.iter().chain(cc) {
        if let Some(name) = &address.name
            && !name.trim().is_empty()
        {
            parts.push(name.clone());
        }
        parts.push(address.address.clone());
    }
    parts.join(" ")
}

pub(crate) fn to_u32(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

pub(crate) fn to_u64(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

pub(crate) fn to_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// Decode the summary columns produced by [`MESSAGE_COLUMNS`].
pub(crate) fn row_to_summary(row: &Row<'_>) -> Result<MessageSummary, StoreError> {
    let from_name: Option<String> = row.get(4)?;
    let from_address: String = row.get(5)?;
    let to_json: String = row.get(6)?;
    let cc_json: String = row.get(7)?;
    let pgp_kind: String = row.get(17)?;
    let pgp_key_id: Option<String> = row.get(18)?;
    let tags_csv: String = row.get(19)?;
    let size_bytes: i64 = row.get(12)?;

    Ok(MessageSummary {
        id: row.get::<_, String>(0)?.into(),
        thread_id: row.get::<_, String>(1)?.into(),
        account_id: row.get::<_, String>(2)?.into(),
        folder_id: row.get::<_, String>(3)?.into(),
        from: EmailAddress {
            name: from_name,
            address: from_address,
        },
        to: decode_addresses(&to_json)?,
        cc: decode_addresses(&cc_json)?,
        subject: row.get(8)?,
        snippet: row.get(9)?,
        sent_at_epoch: row.get(10)?,
        display_time: row.get(11)?,
        size_bytes: to_u64(size_bytes),
        is_read: row.get::<_, i64>(13)? != 0,
        is_starred: row.get::<_, i64>(14)? != 0,
        has_attachments: row.get::<_, i64>(15)? != 0,
        thread_count: to_u32(row.get::<_, i64>(16)?),
        tags: tags_csv
            .split(',')
            .filter(|tag| !tag.is_empty())
            .map(TagId::from)
            .collect(),
        pgp: parse_pgp(&pgp_kind, pgp_key_id)?,
    })
}
