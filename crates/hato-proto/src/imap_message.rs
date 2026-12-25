//! Convert raw IMAP `BODY[]` bytes into a validated [`MessageDetail`].

use hato_domain::{
    AccountId, AttachmentMeta, EmailAddress, FolderId, MessageDetail, MessageId, MessageSummary,
    PgpStatus, ThreadId,
};
use hato_mime::{ReaderBlock, parse_rfc5322, sanitize_html_to_blocks};

use crate::backend::ProtoError;

const SNIPPET_LIMIT: usize = 140;
const QUOTE_PREVIEW_LIMIT: usize = 160;
const FALLBACK_ADDRESS: &str = "unknown@localhost";

pub(crate) fn detail_from_bytes(
    id: MessageId,
    account_id: AccountId,
    folder_id: FolderId,
    raw: &[u8],
    flags: &[String],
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
    let snippet = truncate_chars(&collapse_ws(&body_text), SNIPPET_LIMIT);
    let sent_at_epoch = parsed
        .date
        .as_deref()
        .and_then(parse_rfc2822_epoch)
        .unwrap_or(0);
    let display_time = if sent_at_epoch > 0 {
        let seconds = sent_at_epoch.rem_euclid(86_400);
        format!("{:02}:{:02}", seconds / 3_600, (seconds % 3_600) / 60)
    } else {
        parsed.date.clone().unwrap_or_default()
    };
    let from = safe_address(&parsed.from).unwrap_or_else(|| EmailAddress::new(None, FALLBACK_ADDRESS));
    let to = parsed.to.iter().filter_map(|entry| safe_address(entry)).collect();
    let cc = parsed.cc.iter().filter_map(|entry| safe_address(entry)).collect();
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
    let is_read = flags.iter().any(|flag| flag.eq_ignore_ascii_case("\\Seen"));
    let is_starred = flags.iter().any(|flag| flag.eq_ignore_ascii_case("\\Flagged"));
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
        is_read,
        is_starred,
        has_attachments: !attachments.is_empty(),
        thread_count: 1,
        tags: Vec::new(),
        pgp: if parsed.has_pgp_signature {
            PgpStatus::Unverified
        } else {
            PgpStatus::None
        },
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

fn safe_address(raw: &str) -> Option<EmailAddress> {
    let trimmed = raw.trim();
    let address = if let (Some(start), Some(end)) = (trimmed.rfind('<'), trimmed.rfind('>')) {
        if start < end && !trimmed[start + 1..end].trim().is_empty() {
            let name = trimmed[..start].trim().trim_matches('"').trim();
            let name = (!name.is_empty()).then(|| name.to_owned());
            EmailAddress::new(name.as_deref(), trimmed[start + 1..end].trim())
        } else {
            EmailAddress::new(None, trimmed)
        }
    } else {
        EmailAddress::new(None, trimmed)
    };
    address.validate().ok().map(|()| address)
}

fn scan_quoted_text(text: &str) -> (u32, Option<String>) {
    let mut count = 0u32;
    let mut parts = Vec::new();
    for line in text.lines() {
        if !line.trim_start().starts_with('>') {
            continue;
        }
        let stripped = line.trim_start().trim_start_matches('>').trim();
        if stripped.is_empty() {
            continue;
        }
        count = count.saturating_add(1);
        if parts.len() < 4 {
            parts.push(stripped);
        }
    }
    let preview = (!parts.is_empty())
        .then(|| truncate_chars(&collapse_ws(&parts.join(" ")), QUOTE_PREVIEW_LIMIT))
        .filter(|value| !value.is_empty());
    (count, preview)
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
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

fn parse_rfc2822_epoch(date: &str) -> Option<i64> {
    let trimmed = date.trim();
    let rest = trimmed
        .split_once(',')
        .map_or(trimmed, |(_, after)| after.trim());
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    if tokens.len() < 5 {
        return None;
    }
    let day: i64 = tokens[0].parse().ok()?;
    let month = match tokens[1].to_ascii_lowercase().as_str() {
        "jan" => 1, "feb" => 2, "mar" => 3, "apr" => 4, "may" => 5, "jun" => 6,
        "jul" => 7, "aug" => 8, "sep" => 9, "oct" => 10, "nov" => 11, "dec" => 12,
        _ => return None,
    };
    let raw_year: i64 = tokens[2].parse().ok()?;
    let year = match tokens[2].len() {
        2 if raw_year < 50 => 2000 + raw_year,
        2 => 1900 + raw_year,
        4 => raw_year,
        _ => return None,
    };
    let (hour, minute, second) = parse_time(tokens[3])?;
    let offset = parse_zone(tokens[4])?;
    Some(days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second - offset)
}

fn parse_time(value: &str) -> Option<(i64, i64, i64)> {
    let mut parts = value.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    let second: i64 = match parts.next() {
        Some(token) => token.parse().ok()?,
        None => 0,
    };
    if parts.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    Some((hour, minute, second))
}

fn parse_zone(value: &str) -> Option<i64> {
    let upper = value.to_ascii_uppercase();
    match upper.as_str() {
        "UT" | "UTC" | "GMT" | "Z" => return Some(0),
        "EST" => return Some(-18_000), "EDT" => return Some(-14_400),
        "CST" => return Some(-21_600), "CDT" => return Some(-18_000),
        "MST" => return Some(-25_200), "MDT" => return Some(-21_600),
        "PST" => return Some(-28_800), "PDT" => return Some(-25_200),
        _ => {}
    }
    let bytes = upper.as_bytes();
    if bytes.len() < 5 || !matches!(bytes[0], b'+' | b'-') {
        return None;
    }
    let sign = if bytes[0] == b'+' { 1 } else { -1 };
    let digits: String = upper[1..].chars().filter(|ch| *ch != ':').collect();
    if digits.len() != 4 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let hours: i64 = digits[0..2].parse().ok()?;
    let minutes: i64 = digits[2..4].parse().ok()?;
    (hours <= 23 && minutes <= 59).then_some(sign * (hours * 3_600 + minutes * 60))
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}
