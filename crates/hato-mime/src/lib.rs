#![forbid(unsafe_code)]
//! Standalone MIME toolkit for hato: RFC 5322 parsing, RFC 2047 decoding,
//! HTML-to-reader-block sanitization, quoted replies, and message building.

use serde::{Deserialize, Serialize};
use thiserror::Error;

mod builder;
mod html;
mod parser;

pub use builder::{build_quoted_reply, build_rfc5322_message};
pub use html::sanitize_html_to_blocks;
pub use parser::parse_rfc5322;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedEmail {
    pub from: String, pub to: Vec<String>, pub cc: Vec<String>, pub subject: String,
    pub date: Option<String>, pub message_id: Option<String>, pub in_reply_to: Option<String>,
    pub headers: Vec<(String, String)>, pub text_body: String, pub html_body: Option<String>,
    pub attachments: Vec<ParsedAttachment>, pub has_pgp_signature: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedAttachment {
    pub filename: String, pub mime_type: String, pub size_bytes: usize, pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReaderBlock {
    Paragraph(String), Heading { level: u8, text: String }, CodeBlock(String),
    Quote(String), BulletItem(String), RemoteImagePlaceholder { alt: String, src: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanitizedBody {
    pub blocks: Vec<ReaderBlock>, pub blocked_remote_images: u32, pub plain_snippet: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MimeError {
    #[error("message is empty")] EmptyMessage,
    #[error("malformed header: {0}")] MalformedHeader(String),
    #[error("malformed multipart body: {0}")] MalformedMultipart(String),
    #[error("invalid base64 payload: {0}")] InvalidBase64(String),
}

// ---- Shared codecs (used by both parser and builder) ----

pub(crate) fn hex_val(b: u8) -> Option<u8> {
    match b { b'0'..=b'9' => Some(b - b'0'), b'a'..=b'f' => Some(b - b'a' + 10), b'A'..=b'F' => Some(b - b'A' + 10), _ => None }
}

pub(crate) fn decode_charset(bytes: &[u8], charset: Option<&str>) -> String {
    let lowered = charset.unwrap_or("utf-8").trim().trim_matches('"').to_ascii_lowercase();
    match lowered.split('*').next().unwrap_or(&lowered) {
        "iso-8859-1" | "latin1" | "latin-1" | "windows-1252" | "cp1252" => bytes.iter().map(|&b| b as char).collect(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn b64_val(b: u8) -> Option<u8> {
    match b { b'A'..=b'Z' => Some(b - b'A'), b'a'..=b'z' => Some(b - b'a' + 26), b'0'..=b'9' => Some(b - b'0' + 52), b'+' => Some(62), b'/' => Some(63), _ => None }
}

pub(crate) fn decode_base64(input: &[u8]) -> Result<Vec<u8>, MimeError> {
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let (mut quad, mut n, mut pad) = ([0u8; 4], 0usize, 0usize);
    for &b in input {
        if b.is_ascii_whitespace() { continue; }
        if b == b'=' {
            pad += 1;
            if pad > 2 { return Err(MimeError::InvalidBase64("too much padding".into())); }
            continue;
        }
        if pad > 0 { return Err(MimeError::InvalidBase64("data after padding".into())); }
        let Some(v) = b64_val(b) else { return Err(MimeError::InvalidBase64(format!("invalid byte {b:#04x}"))); };
        quad[n] = v;
        n += 1;
        if n == 4 {
            out.extend_from_slice(&[(quad[0] << 2) | (quad[1] >> 4), (quad[1] << 4) | (quad[2] >> 2), (quad[2] << 6) | quad[3]]);
            n = 0;
        }
    }
    match (n, pad) {
        (0, 0) => Ok(out),
        (2, 0 | 2) => { out.push((quad[0] << 2) | (quad[1] >> 4)); Ok(out) }
        (3, 0 | 1) => { out.extend_from_slice(&[(quad[0] << 2) | (quad[1] >> 4), (quad[1] << 4) | (quad[2] >> 2)]); Ok(out) }
        _ => Err(MimeError::InvalidBase64("truncated or mispadded data".into())),
    }
}

pub(crate) fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let triple = ((chunk[0] as u32) << 16) | ((chunk.get(1).copied().unwrap_or(0) as u32) << 8) | chunk.get(2).copied().unwrap_or(0) as u32;
        out.push(TABLE[((triple >> 18) & 63) as usize] as char);
        out.push(TABLE[((triple >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((triple >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(triple & 63) as usize] as char } else { '=' });
    }
    out
}

fn decode_q_word(input: &[u8]) -> Vec<u8> {
    let (mut out, mut i) = (Vec::with_capacity(input.len()), 0);
    while i < input.len() {
        if input[i] == b'_' { out.push(b' '); i += 1; }
        else if input[i] == b'=' && i + 2 < input.len() {
            match (hex_val(input[i + 1]), hex_val(input[i + 2])) {
                (Some(hi), Some(lo)) => { out.push((hi << 4) | lo); i += 3; }
                _ => { out.push(b'='); i += 1; }
            }
        } else { out.push(input[i]); i += 1; }
    }
    out
}

fn parse_encoded_word(input: &str, start: usize) -> Option<(usize, String, Vec<u8>)> {
    let (charset, rest) = input[start..].strip_prefix("=?")?.split_once('?')?;
    let (encoding, rest) = rest.split_once('?')?;
    let (encoded, after) = rest.split_once("?=")?;
    if charset.is_empty() || charset.bytes().any(|b| b.is_ascii_whitespace() || b == b'=' || b == b'?') || encoding.len() != 1 || encoded.bytes().any(|b| b.is_ascii_whitespace()) { return None; }
    let data = match encoding.as_bytes()[0].to_ascii_uppercase() {
        b'B' => decode_base64(encoded.as_bytes()).ok()?,
        b'Q' => decode_q_word(encoded.as_bytes()),
        _ => return None,
    };
    let charset = charset.split('*').next().unwrap_or(charset).trim_matches('"').to_string();
    Some((input.len() - after.len(), charset, data))
}

fn flush_pending(out: &mut String, pending: &mut Vec<u8>, charset: &str) {
    if !pending.is_empty() { out.push_str(&decode_charset(pending, Some(charset))); pending.clear(); }
}

pub(crate) fn decode_rfc2047(input: &str) -> String {
    let bytes = input.as_bytes();
    let (mut out, mut pending, mut pending_charset) = (String::new(), Vec::new(), String::new());
    let (mut i, mut text_start, mut prev_word) = (0usize, 0usize, false);
    while i < bytes.len() {
        if bytes[i] != b'=' || bytes.get(i + 1) != Some(&b'?') { i += 1; continue; }
        let Some((end, charset, data)) = parse_encoded_word(input, i) else { i += 1; continue; };
        let gap = &input[text_start..i];
        if !(prev_word && gap.chars().all(char::is_whitespace)) && !gap.is_empty() {
            flush_pending(&mut out, &mut pending, &pending_charset);
            out.push_str(gap);
        }
        if !pending.is_empty() && !charset.eq_ignore_ascii_case(&pending_charset) {
            flush_pending(&mut out, &mut pending, &pending_charset);
        }
        if pending.is_empty() { pending_charset = charset; }
        pending.extend_from_slice(&data);
        prev_word = true;
        i = end;
        text_start = end;
    }
    if text_start < bytes.len() {
        flush_pending(&mut out, &mut pending, &pending_charset);
        out.push_str(&input[text_start..]);
    }
    flush_pending(&mut out, &mut pending, &pending_charset);
    out
}

pub(crate) fn encode_rfc2047(value: &str) -> String {
    let clean = value.replace("\r\n", " ").replace(['\r', '\n'], " ");
    if clean.is_ascii() && !clean.bytes().any(|b| b < 0x20 || b == 0x7f) && !clean.contains("=?") { return clean; }
    let mut parts: Vec<String> = Vec::new();
    let mut chunk = String::new();
    for ch in clean.chars() {
        if chunk.len() + ch.len_utf8() > 45 {
            parts.push(format!("=?UTF-8?B?{}?=", encode_base64(chunk.as_bytes())));
            chunk.clear();
        }
        chunk.push(ch);
    }
    if !chunk.is_empty() { parts.push(format!("=?UTF-8?B?{}?=", encode_base64(chunk.as_bytes()))); }
    parts.join(" ")
}
