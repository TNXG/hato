//! Low-level tokenizing and field helpers shared by IMAP builders and parsers.

use crate::backend::ProtoError;

pub(super) fn safe_tag(tag: &str) -> String {
    let cleaned: String = tag
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
        .collect();
    if cleaned.is_empty() {
        "A0001".to_owned()
    } else {
        cleaned
    }
}

pub(super) fn clean_uid_set(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .filter(|ch| ch.is_ascii_digit() || matches!(ch, ':' | ',' | '*'))
        .collect();
    if cleaned.is_empty() {
        "1:*".to_owned()
    } else {
        cleaned
    }
}

pub(super) fn fetch_items(items: &[&str]) -> String {
    let cleaned: Vec<String> = items
        .iter()
        .map(|item| {
            item.chars()
                .filter(|ch| !ch.is_whitespace() && !matches!(ch, '\r' | '\n'))
                .collect::<String>()
        })
        .filter(|item| !item.is_empty())
        .collect();
    if cleaned.is_empty() {
        "UID".to_owned()
    } else {
        cleaned.join(" ")
    }
}

pub(super) fn format_range(start: u64, end: u64) -> String {
    if start == end {
        start.to_string()
    } else {
        format!("{start}:{end}")
    }
}

pub(super) fn parse_uid_token(token: &str) -> Result<u64, ProtoError> {
    let token = token.trim();
    if token.is_empty() || token == "*" || !token.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ProtoError::InvalidResponse(format!(
            "invalid UID token: {token}"
        )));
    }
    token
        .parse()
        .map_err(|_| ProtoError::InvalidResponse(format!("invalid UID token: {token}")))
}

pub(super) fn parse_u64_field(value: &str) -> Result<u64, ProtoError> {
    let token = value.split_whitespace().next().unwrap_or("");
    token
        .parse()
        .map_err(|_| ProtoError::InvalidResponse(format!("invalid numeric field: {value}")))
}

pub(super) fn parse_u32_field(value: &str) -> Result<u32, ProtoError> {
    let token = value.split_whitespace().next().unwrap_or("");
    token
        .parse()
        .map_err(|_| ProtoError::InvalidResponse(format!("invalid numeric field: {value}")))
}

pub(super) fn extract_bracket(text: &str) -> Option<&str> {
    let start = text.find('[')?;
    let relative_end = text[start + 1..].find(']')?;
    Some(&text[start + 1..start + 1 + relative_end])
}

pub(super) fn parse_flag_list(value: &str) -> Vec<String> {
    let trimmed = value.trim();
    let inner = trimmed
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(trimmed);
    inner.split_whitespace().map(str::to_owned).collect()
}

pub(super) fn next_u64(tokens: &[String], index: &mut usize) -> Result<u64, ProtoError> {
    let value = tokens
        .get(*index + 1)
        .ok_or_else(|| ProtoError::InvalidResponse(format!("missing value for {}", tokens[*index])))?;
    let parsed = value.parse().map_err(|_| {
        ProtoError::InvalidResponse(format!("invalid number for {}: {value}", tokens[*index]))
    })?;
    *index += 2;
    Ok(parsed)
}

pub(super) fn tokenize_fetch_list(input: &str) -> Result<Vec<String>, ProtoError> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index].is_whitespace() {
            index += 1;
            continue;
        }
        let start = index;
        if chars[index] == '(' {
            let mut depth = 0usize;
            while index < chars.len() {
                match chars[index] {
                    '(' => depth += 1,
                    ')' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            index += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                index += 1;
            }
            if depth != 0 {
                return Err(ProtoError::InvalidResponse(
                    "unbalanced parentheses in FETCH payload".to_owned(),
                ));
            }
            tokens.push(chars[start..index].iter().collect());
        } else if chars[index] == '"' {
            index += 1;
            let mut escaped = false;
            let mut closed = false;
            while index < chars.len() {
                let ch = chars[index];
                index += 1;
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return Err(ProtoError::InvalidResponse(
                    "unterminated quoted string in FETCH payload".to_owned(),
                ));
            }
            tokens.push(chars[start..index].iter().collect());
        } else {
            while index < chars.len() && !chars[index].is_whitespace() {
                index += 1;
            }
            tokens.push(chars[start..index].iter().collect());
        }
    }
    Ok(tokens)
}
