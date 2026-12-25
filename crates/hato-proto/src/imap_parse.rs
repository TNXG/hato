//! Parsers for LIST, SELECT, SEARCH, and FETCH frames (including literals).

use crate::backend::ProtoError;
use crate::framing::{
    ImapMailboxStatus, ImapResponse, parse_imap_response_line, parse_select_response,
};
use crate::imap_io::{first_line, literal_span};
use crate::imap_client::ImapMailbox;

pub(crate) type FetchFrame = (u64, Vec<String>, Vec<u8>);

pub(crate) fn parse_list_frames(frames: &[Vec<u8>]) -> Result<Vec<ImapMailbox>, ProtoError> {
    let mut mailboxes = Vec::new();
    for frame in frames {
        let line = first_line(frame);
        let ImapResponse::Untagged(text) = parse_imap_response_line(&line)? else {
            continue;
        };
        let trimmed = text.trim_start();
        let upper = trimmed.to_ascii_uppercase();
        if !upper.starts_with("LIST ") && !upper.starts_with("LIST\t") {
            continue;
        }
        let rest = trimmed.get(4..).unwrap_or("").trim_start();
        let mut flags = Vec::new();
        let after_flags = if let Some(after) = rest.strip_prefix('(') {
            let Some(end) = after.find(')') else {
                return Err(ProtoError::InvalidResponse(format!(
                    "malformed LIST flags: {trimmed}"
                )));
            };
            flags.extend(after[..end].split_whitespace().map(str::to_owned));
            after[end + 1..].trim_start()
        } else {
            rest
        };
        let after_delim = if after_flags.starts_with('"') {
            let end = quote_end(after_flags, 1)?;
            after_flags[end + 1..].trim_start()
        } else {
            after_flags
                .split_once(char::is_whitespace)
                .map(|(_, tail)| tail.trim_start())
                .unwrap_or("")
        };
        let name = if after_delim.starts_with('{') {
            let (start, end) = literal_span(frame).ok_or_else(|| {
                ProtoError::InvalidResponse("malformed LIST mailbox literal".to_owned())
            })?;
            String::from_utf8(frame[start..end].to_vec()).map_err(|_| {
                ProtoError::InvalidResponse("invalid LIST mailbox encoding".to_owned())
            })?
        } else if after_delim.starts_with('"') {
            let end = quote_end(after_delim, 1)?;
            unescape_quoted(&after_delim[1..end])
        } else {
            after_delim.trim().to_owned()
        };
        if !name.is_empty() {
            mailboxes.push(ImapMailbox { name, flags });
        }
    }
    Ok(mailboxes)
}

pub(crate) fn parse_select_frames(frames: &[Vec<u8>]) -> Result<ImapMailboxStatus, ProtoError> {
    let lines: Vec<String> = frames.iter().map(|frame| first_line(frame)).collect();
    parse_select_response(&lines)
}

pub(crate) fn parse_search_frames(frames: &[Vec<u8>]) -> Result<Vec<u64>, ProtoError> {
    let mut uids = Vec::new();
    for frame in frames {
        let line = first_line(frame);
        let ImapResponse::Untagged(text) = parse_imap_response_line(&line)? else {
            continue;
        };
        let mut parts = text.split_whitespace();
        let Some(first) = parts.next() else {
            continue;
        };
        if !first.eq_ignore_ascii_case("SEARCH") {
            continue;
        }
        for token in parts {
            if let Ok(uid) = token.parse::<u64>() {
                uids.push(uid);
            }
        }
    }
    uids.sort_unstable();
    uids.dedup();
    Ok(uids)
}

/// Extract `(uid, flags, raw_mime_bytes)` from a `* n FETCH (...)` frame.
pub(crate) fn parse_fetch_frame(frame: &[u8]) -> Result<Option<FetchFrame>, ProtoError> {
    let line = first_line(frame);
    let parsed = parse_imap_response_line(&line)?;
    let ImapResponse::Untagged(text) = parsed else {
        return Ok(None);
    };
    let rest = text.trim();
    let Some((seq, after)) = rest.split_once(' ') else {
        return Ok(None);
    };
    if seq.parse::<u32>().is_err() || !after.trim_start().to_ascii_uppercase().starts_with("FETCH") {
        return Ok(None);
    }
    let Some((start, end)) = literal_span(frame) else {
        return Ok(None);
    };
    let Some(uid) = find_uid(&line) else {
        return Ok(None);
    };
    Ok(Some((uid, find_flags(&line), frame[start..end].to_vec())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_retains_special_use_flags_and_literal_non_english_names() {
        let frames = vec![
            b"* LIST (\\Trash \\HasNoChildren) \"/\" {9}\r\n".iter()
                .copied().chain("废纸篓\r\n".as_bytes().iter().copied()).collect(),
            b"* LIST (\\Junk) \"/\" \"&V4NXPpCuTvY-\"\r\n".to_vec(),
            b"* LIST (\\Noselect) \"/\" \"Parent\"\r\n".to_vec(),
        ];
        let mailboxes = parse_list_frames(&frames).unwrap();
        assert_eq!(mailboxes[0].name, "废纸篓");
        assert!(mailboxes[0].has_flag("\\Trash"));
        assert!(mailboxes[1].has_flag("\\junk"));
        assert!(!mailboxes[2].is_selectable());
    }
}

fn find_uid(header: &str) -> Option<u64> {
    let tokens: Vec<&str> = header
        .split(|ch: char| ch.is_ascii_whitespace() || ch == '(' || ch == ')')
        .filter(|token| !token.is_empty())
        .collect();
    tokens
        .windows(2)
        .find(|pair| pair[0].eq_ignore_ascii_case("UID"))
        .and_then(|pair| pair[1].parse().ok())
}

fn find_flags(header: &str) -> Vec<String> {
    let upper = header.to_ascii_uppercase();
    let Some(position) = upper.find("FLAGS (") else {
        return Vec::new();
    };
    let rest = &header[position + "FLAGS (".len()..];
    let Some(end) = rest.find(')') else {
        return Vec::new();
    };
    rest[..end]
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn quote_end(text: &str, start: usize) -> Result<usize, ProtoError> {
    let bytes = text.as_bytes();
    let mut index = start;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'"' => return Ok(index),
            _ => index += 1,
        }
    }
    Err(ProtoError::InvalidResponse(format!(
        "unterminated quoted string: {text}"
    )))
}

fn unescape_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(ch);
        }
    }
    out
}
