//! IMAP response line, SELECT status, FETCH metadata, and VANISHED parsers.

use crate::backend::ProtoError;

use super::codec::{
    extract_bracket, next_u64, parse_flag_list, parse_u32_field, parse_u64_field,
    tokenize_fetch_list,
};
use super::{
    ImapFetchItem, ImapMailboxStatus, ImapResponse, ImapStatus, ImapVanished,
};

/// Parse one IMAP response line into a tagged, untagged, or continuation form.
pub fn parse_imap_response_line(line: &str) -> Result<ImapResponse, ProtoError> {
    let trimmed = line.trim_end_matches(['\r', '\n']).trim_start();
    if trimmed.is_empty() {
        return Err(ProtoError::InvalidResponse(
            "empty IMAP response line".to_owned(),
        ));
    }
    if let Some(rest) = trimmed.strip_prefix('+') {
        return Ok(ImapResponse::Continuation(rest.trim_start().to_owned()));
    }
    if let Some(rest) = trimmed.strip_prefix('*') {
        return Ok(ImapResponse::Untagged(rest.trim_start().to_owned()));
    }
    let (tag, rest) = trimmed.split_once(' ').ok_or_else(|| {
        ProtoError::InvalidResponse(format!("missing IMAP status in line: {trimmed}"))
    })?;
    let rest = rest.trim_start();
    let (word, text) = match rest.split_once(' ') {
        Some((word, text)) => (word, text.trim_start()),
        None => (rest, ""),
    };
    let status = match word.to_ascii_uppercase().as_str() {
        "OK" => ImapStatus::Ok,
        "NO" => ImapStatus::No,
        "BAD" => ImapStatus::Bad,
        "BYE" => ImapStatus::Bye,
        "PREAUTH" => ImapStatus::PreAuth,
        _ => {
            return Err(ProtoError::InvalidResponse(format!(
                "unknown IMAP status word: {word}"
            )));
        }
    };
    Ok(ImapResponse::Tagged {
        tag: tag.to_owned(),
        status,
        text: text.to_owned(),
    })
}

/// Parse untagged responses and the tagged completion of a `SELECT` command.
pub fn parse_select_response(lines: &[String]) -> Result<ImapMailboxStatus, ProtoError> {
    let mut status = ImapMailboxStatus::default();
    for line in lines {
        match parse_imap_response_line(line)? {
            ImapResponse::Tagged {
                status: tagged_status,
                text,
                ..
            } => {
                if matches!(tagged_status, ImapStatus::No | ImapStatus::Bad) {
                    return Err(ProtoError::InvalidResponse(format!(
                        "SELECT failed: {text}"
                    )));
                }
                let upper = text.to_ascii_uppercase();
                if upper.contains("[READ-ONLY]") {
                    status.read_only = true;
                } else if upper.contains("[READ-WRITE]") {
                    status.read_only = false;
                }
            }
            ImapResponse::Untagged(text) => apply_select_untagged(&mut status, &text)?,
            ImapResponse::Continuation(_) => {}
        }
    }
    Ok(status)
}

/// Parse a `* seq FETCH (...)` line into fetch metadata; non-FETCH lines yield `None`.
pub fn parse_fetch_line(line: &str) -> Result<Option<ImapFetchItem>, ProtoError> {
    let response = parse_imap_response_line(line)?;
    let ImapResponse::Untagged(text) = response else {
        return Ok(None);
    };
    let (seq_token, rest) = text
        .split_once(' ')
        .ok_or_else(|| ProtoError::InvalidResponse(format!("malformed FETCH line: {text}")))?;
    let seq: u32 = seq_token.parse().map_err(|_| {
        ProtoError::InvalidResponse(format!("invalid sequence number: {seq_token}"))
    })?;
    let rest = rest.trim();
    if !rest.to_ascii_uppercase().starts_with("FETCH") {
        return Ok(None);
    }
    let after = rest.get("FETCH".len()..).unwrap_or("").trim();
    let inner = after
        .strip_prefix('(')
        .and_then(|value| value.strip_suffix(')'))
        .ok_or_else(|| ProtoError::InvalidResponse(format!("malformed FETCH payload: {after}")))?;
    if inner.contains('{') {
        return Err(ProtoError::InvalidResponse(
            "IMAP literal in FETCH response requires incremental parsing".to_owned(),
        ));
    }
    let tokens = tokenize_fetch_list(inner)?;
    let mut item = ImapFetchItem {
        seq,
        uid: None,
        modseq: None,
        flags: Vec::new(),
        size: None,
    };
    let mut index = 0;
    while index < tokens.len() {
        let key = tokens[index].to_ascii_uppercase();
        match key.as_str() {
            "UID" => item.uid = Some(next_u64(&tokens, &mut index)?),
            "RFC822.SIZE" => item.size = Some(next_u64(&tokens, &mut index)?),
            "MODSEQ" => {
                let value = tokens.get(index + 1).ok_or_else(|| {
                    ProtoError::InvalidResponse("missing MODSEQ value".to_owned())
                })?;
                let cleaned = value
                    .trim_matches(['(', ')'])
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                item.modseq = Some(cleaned.parse().map_err(|_| {
                    ProtoError::InvalidResponse(format!("invalid MODSEQ value: {value}"))
                })?);
                index += 2;
            }
            "FLAGS" => {
                let value = tokens.get(index + 1).ok_or_else(|| {
                    ProtoError::InvalidResponse("missing FLAGS value".to_owned())
                })?;
                item.flags = parse_flag_list(value);
                index += 2;
            }
            _ => index += 1,
        }
    }
    Ok(Some(item))
}

/// Parse a `* VANISHED (EARLIER) 1:3,7` line; non-VANISHED lines yield `None`.
pub fn parse_vanished_line(line: &str) -> Result<Option<ImapVanished>, ProtoError> {
    let response = parse_imap_response_line(line)?;
    let ImapResponse::Untagged(text) = response else {
        return Ok(None);
    };
    let trimmed = text.trim();
    let mut split = trimmed.splitn(2, char::is_whitespace);
    let word = split.next().unwrap_or("");
    if !word.eq_ignore_ascii_case("VANISHED") {
        return Ok(None);
    }
    let mut rest = split.next().unwrap_or("").trim();
    let mut earlier = false;
    if let Some(after) = rest.strip_prefix('(') {
        let Some(end) = after.find(')') else {
            return Err(ProtoError::InvalidResponse(format!(
                "malformed VANISHED response: {trimmed}"
            )));
        };
        earlier = after[..end].trim().eq_ignore_ascii_case("EARLIER");
        rest = after[end + 1..].trim();
    }
    Ok(Some(ImapVanished {
        earlier,
        uids: super::parse_uid_set(rest)?,
    }))
}

fn apply_select_untagged(status: &mut ImapMailboxStatus, text: &str) -> Result<(), ProtoError> {
    let trimmed = text.trim();
    let mut parts = trimmed.split_whitespace();
    let first = parts.next().unwrap_or("");
    if let Ok(number) = first.parse::<u32>() {
        if let Some(keyword) = parts.next() {
            match keyword.to_ascii_uppercase().as_str() {
                "EXISTS" => status.exists = Some(number),
                "RECENT" => status.recent = Some(number),
                _ => {}
            }
        }
        return Ok(());
    }
    if first.eq_ignore_ascii_case("FLAGS") {
        if let Some(remainder) = trimmed.get(first.len()..) {
            status.flags = parse_flag_list(remainder);
        }
        return Ok(());
    }
    if first.eq_ignore_ascii_case("OK")
        && let Some(bracket) = extract_bracket(trimmed)
    {
        let mut code_parts = bracket.split_whitespace();
        let code = code_parts.next().unwrap_or("").to_ascii_uppercase();
        let remainder = code_parts.collect::<Vec<_>>().join(" ");
        match code.as_str() {
            "UIDVALIDITY" => status.uid_validity = Some(parse_u64_field(&remainder)?),
            "UIDNEXT" => status.uid_next = Some(parse_u64_field(&remainder)?),
            "HIGHESTMODSEQ" => status.highest_modseq = Some(parse_u64_field(&remainder)?),
            "UNSEEN" => status.unseen = Some(parse_u32_field(&remainder)?),
            "PERMANENTFLAGS" => status.permanent_flags = parse_flag_list(&remainder),
            _ => {}
        }
    }
    Ok(())
}
