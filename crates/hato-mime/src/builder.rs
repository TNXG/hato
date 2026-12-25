#![forbid(unsafe_code)]
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{encode_base64, encode_rfc2047};

pub fn build_quoted_reply(sender_display: &str, sent_time: &str, original_body: &str) -> String {
    let mut out = format!("\n\nOn {sent_time}, {sender_display} wrote:\n");
    let trimmed = original_body.trim_end_matches(['\r', '\n']);
    for line in trimmed.lines() {
        if line.trim().is_empty() {
            out.push_str(">\n");
        } else {
            out.push_str("> ");
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn addr_header(addr: &str) -> String {
    let clean = addr.replace(['\r', '\n'], " ");
    if let Some((display, rest)) = clean.rsplit_once('<') {
        let display = encode_rfc2047(display.trim());
        let address = rest.trim().trim_end_matches('>');
        if display.is_empty() { format!("<{address}>") } else { format!("{display} <{address}>") }
    } else {
        encode_rfc2047(clean.trim())
    }
}

fn rfc2822_date() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (hour, min, sec) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize];
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{weekday}, {day:02} {} {year:04} {hour:02}:{min:02}:{sec:02} +0000", months[(month - 1) as usize])
}

fn message_id(subject: &str, body: &str) -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in subject.bytes().chain(body.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("<{hash:016x}.{nanos:x}@hato.local>")
}

pub fn build_rfc5322_message(
    from: &str,
    to: &[String],
    cc: &[String],
    subject: &str,
    body_text: &str,
    in_reply_to: Option<&str>,
) -> String {
    let mut out = String::new();
    out.push_str(&format!("From: {}\r\n", addr_header(from)));
    out.push_str(&format!("To: {}\r\n", to.iter().map(|a| addr_header(a)).collect::<Vec<_>>().join(", ")));
    if !cc.is_empty() {
        out.push_str(&format!("Cc: {}\r\n", cc.iter().map(|a| addr_header(a)).collect::<Vec<_>>().join(", ")));
    }
    out.push_str(&format!(
        "Subject: {}\r\nDate: {}\r\nMessage-ID: {}\r\n",
        encode_rfc2047(subject),
        rfc2822_date(),
        message_id(subject, body_text)
    ));
    if let Some(reply) = in_reply_to {
        let clean = reply.trim().replace(['\r', '\n'], " ");
        if !clean.is_empty() {
            let id = if clean.starts_with('<') && clean.ends_with('>') { clean } else { format!("<{clean}>") };
            out.push_str(&format!("In-Reply-To: {id}\r\n"));
        }
    }
    let normalized = body_text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n");
    let is_7bit = normalized.bytes().all(|b| b == b'\r' || b == b'\n' || b == b'\t' || (0x20..=0x7e).contains(&b));
    out.push_str("MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n");
    if is_7bit {
        out.push_str("Content-Transfer-Encoding: 7bit\r\n\r\n");
        out.push_str(&normalized);
    } else {
        out.push_str("Content-Transfer-Encoding: base64\r\n\r\n");
        for chunk in normalized.as_bytes().chunks(57) {
            out.push_str(&encode_base64(chunk));
            out.push_str("\r\n");
        }
    }
    out
}
