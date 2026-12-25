#![forbid(unsafe_code)]
use crate::{MimeError, ParsedAttachment, ParsedEmail, decode_base64, decode_charset, decode_rfc2047, hex_val};

fn next_line(raw: &[u8], pos: usize) -> (usize, usize) {
    let Some(off) = raw[pos..].iter().position(|&b| b == b'\n') else { return (raw.len(), raw.len()); };
    let nl = pos + off;
    (if nl > pos && raw[nl - 1] == b'\r' { nl - 1 } else { nl }, nl + 1)
}
fn locate_body(raw: &[u8]) -> (usize, usize) {
    let mut pos = 0;
    while pos < raw.len() {
        let (line_end, next) = next_line(raw, pos);
        if line_end == pos { return (pos, next); }
        pos = next;
    }
    (raw.len(), raw.len())
}
fn bad_header(line: &str) -> MimeError { MimeError::MalformedHeader(line.trim().to_string()) }
fn parse_headers(header_bytes: &[u8]) -> Result<Vec<(String, String)>, MimeError> {
    let text = String::from_utf8_lossy(header_bytes);
    let mut headers: Vec<(String, String)> = Vec::new();
    for raw_line in text.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.is_empty() { continue; }
        if line.starts_with([' ', '\t']) {
            let Some((_, value)) = headers.last_mut() else { return Err(bad_header(line)); };
            value.push_str(line);
        } else if let Some((name, value)) = line.split_once(':') {
            let name = name.trim();
            if name.is_empty() || name.contains([' ', '\t']) { return Err(bad_header(line)); }
            headers.push((name.to_string(), value.trim().to_string()));
        } else { return Err(bad_header(line)); }
    }
    for (_, value) in &mut headers { *value = value.trim().to_string(); }
    Ok(headers)
}
fn get_header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> { headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str()) }
fn unescape_quoted(s: &str) -> String {
    let (mut out, mut escaped) = (String::with_capacity(s.len()), false);
    for ch in s.chars() {
        if escaped { out.push(ch); escaped = false; }
        else if ch == '\\' { escaped = true; }
        else { out.push(ch); }
    }
    if escaped { out.push('\\'); }
    out
}
fn split_params(value: &str) -> (String, Vec<(String, String)>) {
    let (mut segments, mut cur, mut quoted, mut escaped) = (Vec::new(), String::new(), false, false);
    for ch in value.chars() {
        if escaped { cur.push(ch); escaped = false; }
        else if ch == '\\' && quoted { cur.push(ch); escaped = true; }
        else if ch == '"' { quoted = !quoted; cur.push(ch); }
        else if ch == ';' && !quoted { segments.push(std::mem::take(&mut cur)); }
        else { cur.push(ch); }
    }
    segments.push(cur);
    let main = segments.first().map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    let mut params = Vec::new();
    for seg in segments.iter().skip(1) {
        let Some((key, val)) = seg.split_once('=') else { continue; };
        let key = key.trim().to_ascii_lowercase();
        let val = val.trim();
        let val = if val.len() >= 2 && val.starts_with('"') && val.ends_with('"') { unescape_quoted(&val[1..val.len() - 1]) } else { val.to_string() };
        if !key.is_empty() { params.push((key, val)); }
    }
    (main, params)
}
fn percent_decode(input: &str) -> Vec<u8> {
    let (bytes, mut out, mut i) = (input.as_bytes(), Vec::with_capacity(input.len()), 0);
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo); i += 3; continue;
        }
        out.push(bytes[i]); i += 1;
    }
    out
}
fn decode_ext_param(value: &str) -> Option<String> {
    let (charset, rest) = value.split_once('\'')?;
    let (_, encoded) = rest.split_once('\'')?;
    Some(decode_charset(&percent_decode(encoded), Some(charset)))
}
fn param<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> { params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()) }
fn filename_param(params: &[(String, String)]) -> Option<String> {
    param(params, "filename*").and_then(decode_ext_param).or_else(|| param(params, "filename").map(decode_rfc2047))
}
fn decode_qp(input: &[u8]) -> Vec<u8> {
    let (mut out, mut i) = (Vec::with_capacity(input.len()), 0);
    while i < input.len() {
        if input[i] != b'=' { out.push(input[i]); i += 1; continue; }
        if input.get(i + 1) == Some(&b'\n') { i += 2; continue; }
        if input.get(i + 1) == Some(&b'\r') && input.get(i + 2) == Some(&b'\n') { i += 3; continue; }
        let hex_at = |off: usize| input.get(off).copied().and_then(hex_val);
        if let (Some(hi), Some(lo)) = (hex_at(i + 1), hex_at(i + 2)) { out.push((hi << 4) | lo); i += 3; continue; }
        out.push(b'='); i += 1;
    }
    out
}
fn normalize_newlines(text: String) -> String { if text.contains('\r') { text.replace("\r\n", "\n").replace('\r', "\n") } else { text } }
fn decode_transfer(raw: &[u8], headers: &[(String, String)]) -> Result<Vec<u8>, MimeError> {
    match get_header(headers, "Content-Transfer-Encoding").unwrap_or("7bit").trim().to_ascii_lowercase().as_str() {
        "base64" => decode_base64(raw), "quoted-printable" => Ok(decode_qp(raw)), _ => Ok(raw.to_vec()),
    }
}
struct ContentType { kind: String, params: Vec<(String, String)> }
fn parse_content_type(headers: &[(String, String)]) -> ContentType {
    let Some(raw) = get_header(headers, "Content-Type") else {
        return ContentType { kind: "text/plain".into(), params: vec![("charset".into(), "us-ascii".into())] };
    };
    let (main, params) = split_params(raw);
    ContentType { kind: if main.contains('/') { main } else { "text/plain".into() }, params }
}
fn trim_part_end(body: &[u8], start: usize, end: usize) -> usize {
    let end = if end > start && body[end - 1] == b'\n' { end - 1 } else { end };
    if end > start && body[end - 1] == b'\r' { end - 1 } else { end }
}
fn split_multipart<'a>(body: &'a [u8], boundary: &str) -> Result<Vec<&'a [u8]>, MimeError> {
    if boundary.is_empty() { return Err(MimeError::MalformedMultipart("empty boundary".into())); }
    let marker = format!("--{boundary}");
    let (mut parts, mut current, mut found, mut pos) = (Vec::new(), None, false, 0);
    while pos < body.len() {
        let (line_start, (line_end, next)) = (pos, next_line(body, pos));
        if let Some(rest) = body[line_start..line_end].strip_prefix(marker.as_bytes()) {
            let closing = rest.starts_with(b"--");
            if closing || rest.is_empty() || rest[0].is_ascii_whitespace() {
                found = true;
                if let Some(start) = current.take() { parts.push(&body[start..trim_part_end(body, start, line_start).max(start)]); }
                if closing { break; }
                current = Some(next);
            }
        }
        pos = next;
    }
    if !found { return Err(MimeError::MalformedMultipart(format!("boundary --{boundary} not found"))); }
    if let Some(start) = current { parts.push(&body[start..trim_part_end(body, start, body.len()).max(start)]); }
    Ok(parts)
}
#[derive(Clone, Copy)] enum MergeMode { Replace, Append }
#[derive(Default)]
struct PartOutput { text_body: Option<String>, html_body: Option<String>, attachments: Vec<ParsedAttachment>, has_pgp_signature: bool }
fn merge_body(slot: &mut Option<String>, text: String, mode: MergeMode) {
    match (slot.as_mut(), mode) {
        (Some(existing), MergeMode::Append) => {
            if !existing.is_empty() && !text.is_empty() { existing.push('\n'); }
            existing.push_str(&text);
        }
        _ => *slot = Some(text),
    }
}
fn push_attachment(out: &mut PartOutput, ctype: &ContentType, filename: Option<String>, fallback: &str, data: Vec<u8>) {
    out.attachments.push(ParsedAttachment {
        filename: filename.unwrap_or_else(|| fallback.to_string()), mime_type: ctype.kind.clone(), size_bytes: data.len(), data,
    });
}
fn process_part(headers: &[(String, String)], body: &[u8], out: &mut PartOutput, mode: MergeMode) -> Result<(), MimeError> {
    let ctype = parse_content_type(headers);
    let (main_type, subtype) = ctype.kind.split_once('/').unwrap_or((ctype.kind.as_str(), ""));
    if main_type == "multipart" {
        let boundary = param(&ctype.params, "boundary").ok_or_else(|| MimeError::MalformedMultipart("missing boundary parameter".into()))?;
        let parts = split_multipart(body, boundary)?;
        if subtype == "signed" && ctype.params.iter().any(|(k, v)| k == "protocol" && v.to_ascii_lowercase().contains("pgp-signature")) { out.has_pgp_signature = true; }
        let child_mode = if subtype == "alternative" { MergeMode::Replace } else { MergeMode::Append };
        for part in parts.into_iter().filter(|part| !part.trim_ascii().is_empty()) {
            let (header_end, body_start) = locate_body(part);
            let child_headers = parse_headers(&part[..header_end])?;
            if parse_content_type(&child_headers).kind == "application/pgp-signature" { out.has_pgp_signature = true; continue; }
            process_part(&child_headers, &part[body_start..], out, child_mode)?;
        }
        return Ok(());
    }
    let disposition = get_header(headers, "Content-Disposition").map(split_params);
    let disp_kind = disposition.as_ref().map(|(kind, _)| kind.as_str()).unwrap_or("");
    let filename = disposition.as_ref().and_then(|(_, p)| filename_param(p)).or_else(|| filename_param(&ctype.params));
    let data = decode_transfer(body, headers)?;
    let fallback = if subtype.is_empty() { "attachment".to_string() } else { format!("attachment.{subtype}") };
    if disp_kind == "attachment" || filename.is_some() {
        push_attachment(out, &ctype, filename, &fallback, data);
        return Ok(());
    }
    let charset = param(&ctype.params, "charset");
    match ctype.kind.as_str() {
        "text/plain" => merge_body(&mut out.text_body, normalize_newlines(decode_charset(&data, charset)), mode),
        "text/html" => merge_body(&mut out.html_body, normalize_newlines(decode_charset(&data, charset)), mode),
        _ => push_attachment(out, &ctype, filename, &fallback, data),
    }
    Ok(())
}
fn split_addresses(raw: &str) -> Vec<String> {
    let (mut out, mut cur) = (Vec::new(), String::new());
    let (mut quoted, mut escaped, mut angle, mut paren) = (false, false, 0u32, 0u32);
    for ch in raw.chars() {
        if escaped { cur.push(ch); escaped = false; continue; }
        if ch == '\\' && quoted { cur.push(ch); escaped = true; continue; }
        match ch {
            '"' => { quoted = !quoted; cur.push(ch); }
            '(' if !quoted => { paren += 1; cur.push(ch); }
            ')' if !quoted && paren > 0 => { paren -= 1; cur.push(ch); }
            '<' if !quoted => { angle += 1; cur.push(ch); }
            '>' if !quoted && angle > 0 => { angle -= 1; cur.push(ch); }
            ',' if !quoted && angle == 0 && paren == 0 => {
                if !cur.trim().is_empty() { out.push(decode_rfc2047(cur.trim())); }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() { out.push(decode_rfc2047(cur.trim())); }
    out
}
pub fn parse_rfc5322(raw: &[u8]) -> Result<ParsedEmail, MimeError> {
    if raw.trim_ascii().is_empty() { return Err(MimeError::EmptyMessage); }
    let (header_end, body_start) = locate_body(raw);
    if header_end == 0 || raw[..header_end].trim_ascii().is_empty() { return Err(MimeError::MalformedHeader("message has no header fields".into())); }
    let headers = parse_headers(&raw[..header_end])?;
    let mut out = PartOutput::default();
    process_part(&headers, &raw[body_start..], &mut out, MergeMode::Replace)?;
    if out.text_body.as_deref().is_some_and(|text| text.contains("-----BEGIN PGP SIGNATURE-----")) { out.has_pgp_signature = true; }
    let headers_decoded = headers.iter().map(|(name, value)| (name.clone(), decode_rfc2047(value))).collect(); let opt_header = |name: &str| get_header(&headers, name).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    Ok(ParsedEmail {
        from: get_header(&headers, "From").map(decode_rfc2047).unwrap_or_default(),
        to: get_header(&headers, "To").map(split_addresses).unwrap_or_default(),
        cc: get_header(&headers, "Cc").map(split_addresses).unwrap_or_default(),
        subject: get_header(&headers, "Subject").map(decode_rfc2047).unwrap_or_default(),
        date: opt_header("Date"), message_id: opt_header("Message-ID"), in_reply_to: opt_header("In-Reply-To"),
        headers: headers_decoded, text_body: out.text_body.unwrap_or_default(), html_body: out.html_body,
        attachments: out.attachments, has_pgp_signature: out.has_pgp_signature,
    })
}
