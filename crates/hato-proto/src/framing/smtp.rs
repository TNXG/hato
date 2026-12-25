//! Pure SMTP command builders (RFC 5321) and reply parsers.

use hato_domain::EmailAddress;

use crate::backend::ProtoError;

/// A fully received SMTP reply, possibly spanning multiple lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtpReply {
    /// Three-digit reply code shared by all lines.
    pub code: u16,
    /// Text of each reply line in order.
    pub lines: Vec<String>,
}

impl SmtpReply {
    /// `true` for a 2xx positive completion reply.
    pub fn is_positive(&self) -> bool {
        (200..300).contains(&self.code)
    }

    /// `true` for the 354 start-mail-input intermediate reply.
    pub fn is_intermediate(&self) -> bool {
        self.code == 354
    }

    /// `true` for a 4xx transient or 5xx permanent failure reply.
    pub fn is_error(&self) -> bool {
        self.code >= 400
    }

    /// Join all reply line texts with newlines.
    pub fn message(&self) -> String {
        self.lines.join("\n")
    }
}

/// Build an `EHLO` command with a sanitized domain or address literal.
pub fn smtp_ehlo(client_name: &str) -> String {
    let cleaned: String = client_name
        .trim()
        .chars()
        .filter(|ch| {
            ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | '[' | ']' | ':')
        })
        .collect();
    let domain = if cleaned.is_empty() {
        "localhost".to_owned()
    } else {
        cleaned
    };
    format!("EHLO {domain}\r\n")
}

/// Build a `MAIL FROM:<...>` command, rejecting malformed senders.
pub fn smtp_mail_from(sender: &str) -> Result<String, ProtoError> {
    let address = validate_mailbox(sender)?;
    Ok(format!("MAIL FROM:<{address}>\r\n"))
}

/// Build a `RCPT TO:<...>` command, rejecting malformed recipients.
pub fn smtp_rcpt_to(recipient: &str) -> Result<String, ProtoError> {
    let address = validate_mailbox(recipient)?;
    Ok(format!("RCPT TO:<{address}>\r\n"))
}

/// Build the `DATA` command that requests mail input.
pub fn smtp_data() -> String {
    "DATA\r\n".to_owned()
}

/// Build the `QUIT` command.
pub fn smtp_quit() -> String {
    "QUIT\r\n".to_owned()
}

/// Build the `RSET` command.
pub fn smtp_rset() -> String {
    "RSET\r\n".to_owned()
}

/// Normalize mixed CRLF/LF/CR line endings to canonical CRLF.
pub fn normalize_crlf(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 16);
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str("\r\n");
            }
            '\n' => out.push_str("\r\n"),
            _ => out.push(ch),
        }
    }
    out
}

/// Apply RFC 5321 transparency (dot-stuffing) to a message body.
///
/// Line endings are normalized to CRLF and every line starting with `.` gains
/// one additional leading dot.
pub fn dot_stuff(data: &str) -> String {
    let normalized = normalize_crlf(data);
    normalized
        .split("\r\n")
        .map(|line| {
            if line.starts_with('.') {
                format!(".{line}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Build the complete payload sent after a 354 reply: dot-stuffed body plus
/// the terminating `.<CRLF>` line.
pub fn smtp_data_payload(data: &str) -> String {
    if data.is_empty() {
        return ".\r\n".to_owned();
    }
    let stuffed = dot_stuff(data);
    let mut out = String::with_capacity(stuffed.len() + 5);
    out.push_str(&stuffed);
    if !stuffed.ends_with("\r\n") {
        out.push_str("\r\n");
    }
    out.push_str(".\r\n");
    out
}

/// Parse a single SMTP reply line into `(code, has_more_lines, text)`.
pub fn parse_smtp_line(line: &str) -> Result<(u16, bool, String), ProtoError> {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let bytes = trimmed.as_bytes();
    if bytes.len() < 3 || !bytes[..3].iter().all(u8::is_ascii_digit) {
        return Err(ProtoError::InvalidResponse(format!(
            "malformed SMTP reply code: {trimmed}"
        )));
    }
    let code = u16::from(bytes[0] - b'0') * 100
        + u16::from(bytes[1] - b'0') * 10
        + u16::from(bytes[2] - b'0');
    if !(100..600).contains(&code) {
        return Err(ProtoError::InvalidResponse(format!(
            "out-of-range SMTP reply code: {code}"
        )));
    }
    let rest = trimmed.get(3..).ok_or_else(|| {
        ProtoError::InvalidResponse(format!("malformed SMTP reply line: {trimmed}"))
    })?;
    if rest.is_empty() {
        return Ok((code, false, String::new()));
    }
    let mut chars = rest.chars();
    let separator = chars.next().unwrap_or('\0');
    let text = chars.as_str().to_owned();
    match separator {
        '-' => Ok((code, true, text)),
        ' ' => Ok((code, false, text)),
        _ => Err(ProtoError::InvalidResponse(format!(
            "malformed SMTP reply separator in line: {trimmed}"
        ))),
    }
}

/// Parse a complete SMTP reply from its individual lines.
pub fn parse_smtp_reply(lines: &[String]) -> Result<SmtpReply, ProtoError> {
    let non_empty: Vec<&String> = lines
        .iter()
        .filter(|line| !line.trim_end_matches(['\r', '\n']).is_empty())
        .collect();
    if non_empty.is_empty() {
        return Err(ProtoError::InvalidResponse(
            "empty SMTP reply".to_owned(),
        ));
    }
    let mut code: Option<u16> = None;
    let mut texts = Vec::with_capacity(non_empty.len());
    let mut finished = false;
    for line in non_empty {
        if finished {
            return Err(ProtoError::InvalidResponse(
                "unexpected data after SMTP reply terminator".to_owned(),
            ));
        }
        let (line_code, more, text) = parse_smtp_line(line)?;
        match code {
            Some(expected) if expected != line_code => {
                return Err(ProtoError::InvalidResponse(format!(
                    "mismatched SMTP reply codes: {expected} vs {line_code}"
                )));
            }
            None => code = Some(line_code),
            _ => {}
        }
        texts.push(text);
        if !more {
            finished = true;
        }
    }
    if !finished {
        return Err(ProtoError::InvalidResponse(
            "incomplete multi-line SMTP reply".to_owned(),
        ));
    }
    let Some(code) = code else {
        return Err(ProtoError::InvalidResponse(
            "empty SMTP reply".to_owned(),
        ));
    };
    Ok(SmtpReply { code, lines: texts })
}

/// Parse a complete SMTP reply from a raw CRLF or LF delimited buffer.
pub fn parse_smtp_response(raw: &str) -> Result<SmtpReply, ProtoError> {
    let lines: Vec<String> = raw.split('\n').map(str::to_owned).collect();
    parse_smtp_reply(&lines)
}

fn validate_mailbox(raw: &str) -> Result<String, ProtoError> {
    let trimmed = raw.trim();
    let valid_shape = EmailAddress::new(None, trimmed).validate().is_ok();
    let safe = !trimmed.is_empty()
        && trimmed.bytes().all(|byte| {
            byte.is_ascii_graphic()
                && !matches!(
                    byte,
                    b'<' | b'>' | b'(' | b')' | b'[' | b']' | b'\\' | b'"' | b',' | b';' | b':'
                )
        });
    if valid_shape && safe {
        Ok(trimmed.to_owned())
    } else {
        Err(ProtoError::InvalidAddress(raw.to_owned()))
    }
}
