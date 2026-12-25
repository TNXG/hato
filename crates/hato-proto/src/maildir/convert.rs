//! Convert raw RFC 5322 bytes into a validated [`MessageDetail`] using `hato-mime`.

use hato_domain::{
    AccountId, AttachmentMeta, EmailAddress, FolderId, MessageDetail, MessageId, MessageSummary,
    PgpStatus, ThreadId,
};
use hato_mime::{ReaderBlock, parse_rfc5322, sanitize_html_to_blocks};

use crate::backend::ProtoError;

use super::date::{format_display_time, parse_rfc2822_epoch};

const SNIPPET_LIMIT: usize = 140;
const QUOTE_PREVIEW_LIMIT: usize = 160;
const FALLBACK_ADDRESS: &str = "unknown@localhost";

/// Parse `raw` bytes into a full message detail suitable for storage.
pub(super) fn detail_from_bytes(
    id: MessageId,
    account_id: AccountId,
    folder_id: FolderId,
    raw: &[u8],
) -> Result<MessageDetail, ProtoError> {
    let parsed = parse_rfc5322(raw)?;
    let blocked_remote_images;
    let (body_text, quote_count, quote_preview) = match parsed.html_body.as_deref() {
        Some(html) => {
            let sanitized = sanitize_html_to_blocks(html);
            blocked_remote_images = sanitized.blocked_remote_images;
            let quotes: Vec<String> = sanitized
                .blocks
                .iter()
                .filter_map(|block| match block {
                    ReaderBlock::Quote(text) if !text.trim().is_empty() => Some(text.clone()),
                    _ => None,
                })
                .collect();
            let text = if parsed.text_body.trim().is_empty() {
                sanitized.plain_snippet
            } else {
                parsed.text_body.clone()
            };
            if quotes.is_empty() {
                let (count, preview) = scan_quoted_text(&text);
                (text, count, preview)
            } else {
                let preview = quotes
                    .first()
                    .map(|quote| truncate_chars(&collapse_ws(quote), QUOTE_PREVIEW_LIMIT));
                let count = u32::try_from(quotes.len()).unwrap_or(u32::MAX);
                (text, count, preview)
            }
        }
        None => {
            blocked_remote_images = 0;
            let text = parsed.text_body.clone();
            let (count, preview) = scan_quoted_text(&text);
            (text, count, preview)
        }
    };
    let snippet = make_snippet(&body_text, SNIPPET_LIMIT);
    let sent_at_epoch = parsed
        .date
        .as_deref()
        .and_then(parse_rfc2822_epoch)
        .unwrap_or(0);
    let display_time = format_display_time(sent_at_epoch, parsed.date.as_deref());
    let from = parse_safe_address(&parsed.from).unwrap_or_else(fallback_address);
    let to = parse_address_list(&parsed.to);
    let cc = parse_address_list(&parsed.cc);
    let thread_key = parsed
        .message_id
        .as_deref()
        .map(|value| value.trim().trim_matches(['<', '>']).trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| id.0.clone());
    let attachments: Vec<AttachmentMeta> = parsed
        .attachments
        .iter()
        .enumerate()
        .map(|(index, attachment)| AttachmentMeta {
            id: format!("{}-att-{}", id.0, index + 1),
            filename: if attachment.filename.trim().is_empty() {
                format!("attachment-{}", index + 1)
            } else {
                attachment.filename.clone()
            },
            mime_type: if attachment.mime_type.trim().is_empty() {
                "application/octet-stream".to_owned()
            } else {
                attachment.mime_type.clone()
            },
            size_bytes: attachment.size_bytes as u64,
        })
        .collect();
    let pgp = if parsed.has_pgp_signature {
        PgpStatus::Unverified
    } else {
        PgpStatus::None
    };
    let summary = MessageSummary {
        id,
        thread_id: ThreadId::new(thread_key),
        account_id,
        folder_id,
        from,
        to,
        cc,
        subject: parsed.subject.clone(),
        snippet,
        sent_at_epoch,
        display_time,
        size_bytes: raw.len() as u64,
        is_read: false,
        is_starred: false,
        has_attachments: !attachments.is_empty(),
        thread_count: 1,
        tags: Vec::new(),
        pgp,
    };
    Ok(MessageDetail {
        summary,
        body_text,
        body_html: parsed.html_body,
        headers: parsed.headers,
        attachments,
        blocked_remote_images,
        quoted_history_count: quote_count,
        quoted_preview: quote_preview,
    })
}

/// Extract a display name and bare address from `Name <addr>` or `addr`.
fn parse_address(raw: &str) -> EmailAddress {
    let trimmed = raw.trim();
    if let (Some(start), Some(end)) = (trimmed.rfind('<'), trimmed.rfind('>'))
        && start < end
    {
        let address = trimmed[start + 1..end].trim();
        if !address.is_empty() {
            let name_part = trimmed[..start].trim().trim_matches('"').trim();
            let name = (!name_part.is_empty()).then(|| name_part.to_owned());
            return EmailAddress::new(name.as_deref(), address);
        }
    }
    EmailAddress::new(None, trimmed)
}

fn parse_safe_address(raw: &str) -> Option<EmailAddress> {
    let address = parse_address(raw);
    address.validate().ok().map(|()| address)
}

fn fallback_address() -> EmailAddress {
    EmailAddress::new(None, FALLBACK_ADDRESS)
}

fn parse_address_list(raw: &[String]) -> Vec<EmailAddress> {
    raw.iter()
        .filter_map(|entry| parse_safe_address(entry))
        .collect()
}

fn scan_quoted_text(text: &str) -> (u32, Option<String>) {
    let mut count = 0u32;
    let mut preview_parts = Vec::new();
    for line in text.lines() {
        let stripped = line.trim_start().strip_prefix('>').unwrap_or("").trim();
        if line.trim_start().starts_with('>') && !stripped.is_empty() {
            count = count.saturating_add(1);
            if preview_parts.len() < 4 {
                preview_parts.push(stripped);
            }
        }
    }
    let preview = if preview_parts.is_empty() {
        None
    } else {
        let joined = collapse_ws(&preview_parts.join(" "));
        Some(truncate_chars(&joined, QUOTE_PREVIEW_LIMIT)).filter(|value| !value.is_empty())
    };
    (count, preview)
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn make_snippet(text: &str, limit: usize) -> String {
    let collapsed = collapse_ws(text);
    truncate_chars(&collapsed, limit)
}

fn truncate_chars(text: &str, limit: usize) -> String {
    if limit == 0 {
        return String::new();
    }
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        out.pop();
        out.push('…');
    }
    out
}
