#![forbid(unsafe_code)]
use crate::{ReaderBlock, SanitizedBody};
const SKIP_CONTENT: &[&str] = &["script", "style", "title", "noscript", "template", "iframe", "object", "svg", "math"];
const BLOCK_TAGS: &[&str] = &["p", "div", "section", "article", "main", "header", "footer", "aside", "nav", "figure", "figcaption", "table", "thead", "tbody", "tfoot", "tr", "address", "dl", "dt", "dd", "ul", "ol", "hr"];
fn entity_char(entity: &str) -> Option<char> {
    let lower = entity.to_ascii_lowercase();
    match lower.as_str() {
        "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'),
        "apos" => Some('\''), "nbsp" => Some(' '), _ => {
            let num = lower.strip_prefix('#')?;
            let code = if let Some(hex) = num.strip_prefix('x') { u32::from_str_radix(hex, 16).ok()? } else { num.parse().ok()? };
            char::from_u32(code)
        }
    }
}
fn decode_entities(input: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(input.len()), input);
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        if let Some(semi) = after.find(';').filter(|&i| i <= 12)
            && let Some(ch) = entity_char(&after[..semi])
        {
            out.push(ch); rest = &after[semi + 1..]; continue;
        }
        out.push('&'); rest = after;
    }
    out.push_str(rest);
    out
}
enum Token { Text(String), Start { name: String, attrs: Vec<(String, String)>, self_close: bool }, End(String) }
fn is_tag_name_byte(b: u8) -> bool { b.is_ascii_alphanumeric() || matches!(b, b'-' | b':' | b'_') }
fn skip_element(src: &str, from: usize, name: &str) -> usize {
    let lower = src[from..].to_ascii_lowercase();
    let Some(off) = lower.find(&format!("</{name}")) else { return src.len(); };
    let close_start = from + off;
    src[close_start..].find('>').map_or(src.len(), |gt| close_start + gt + 1)
}
fn parse_attrs(src: &str, mut j: usize) -> (Vec<(String, String)>, bool, usize) {
    let (bytes, mut attrs, mut self_close) = (src.as_bytes(), Vec::new(), false);
    while j < bytes.len() {
        while j < bytes.len() && bytes[j].is_ascii_whitespace() { j += 1; }
        if j >= bytes.len() { break; }
        if bytes[j] == b'>' { j += 1; break; }
        if bytes[j] == b'/' { self_close = true; j += 1; continue; }
        let name_start = j;
        while j < bytes.len() && !bytes[j].is_ascii_whitespace() && !matches!(bytes[j], b'=' | b'>' | b'/') { j += 1; }
        let name = src[name_start..j].to_ascii_lowercase();
        if name.is_empty() { j += 1; continue; }
        while j < bytes.len() && bytes[j].is_ascii_whitespace() { j += 1; }
        let mut value = String::new();
        if bytes.get(j) == Some(&b'=') {
            j += 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() { j += 1; }
            if let Some(&quote) = bytes.get(j).filter(|&&b| b == b'"' || b == b'\'') {
                j += 1;
                let val_start = j;
                while j < bytes.len() && bytes[j] != quote { j += 1; }
                value = decode_entities(&src[val_start..j]);
                if j < bytes.len() { j += 1; }
            } else {
                let val_start = j;
                while j < bytes.len() && !bytes[j].is_ascii_whitespace() && bytes[j] != b'>' { j += 1; }
                value = decode_entities(&src[val_start..j]);
            }
        }
        attrs.push((name, value));
    }
    (attrs, self_close, j)
}
fn tokenize(src: &str) -> Vec<Token> {
    let (bytes, mut tokens, mut i) = (src.as_bytes(), Vec::new(), 0);
    while i < bytes.len() {
        if bytes[i] != b'<' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'<' { i += 1; }
            tokens.push(Token::Text(decode_entities(&src[start..i])));
            continue;
        }
        if src[i..].starts_with("<!--") {
            i = src[i + 4..].find("-->").map_or(bytes.len(), |p| i + 4 + p + 3);
            continue;
        }
        let Some(next) = bytes.get(i + 1).copied() else {
            tokens.push(Token::Text("<".into())); i += 1; continue;
        };
        if next == b'!' || next == b'?' {
            i = src[i..].find('>').map_or(bytes.len(), |p| i + p + 1);
            continue;
        }
        let (name_start, mut j) = if next == b'/' { (i + 2, i + 2) } else if next.is_ascii_alphabetic() { (i + 1, i + 1) } else {
            tokens.push(Token::Text("<".into())); i += 1; continue;
        };
        while j < bytes.len() && is_tag_name_byte(bytes[j]) { j += 1; }
        let name = src[name_start..j].to_ascii_lowercase();
        if next == b'/' {
            i = src[j..].find('>').map_or(bytes.len(), |p| j + p + 1);
            if !name.is_empty() { tokens.push(Token::End(name)); }
            continue;
        }
        let (attrs, self_close, end) = parse_attrs(src, j);
        if SKIP_CONTENT.contains(&name.as_str()) {
            i = if self_close { end } else { skip_element(src, end, &name) };
            continue;
        }
        tokens.push(Token::Start { name, attrs, self_close });
        i = end;
    }
    tokens
}
enum Kind { Paragraph, Heading(u8), Bullet }
struct Sanitizer {
    blocks: Vec<ReaderBlock>, buf: String, kind: Kind, quote_depth: u32, pre: bool, code: String, blocked: u32,
}
impl Sanitizer {
    fn new() -> Self {
        Self { blocks: Vec::new(), buf: String::new(), kind: Kind::Paragraph, quote_depth: 0, pre: false, code: String::new(), blocked: 0 }
    }
    fn append_collapsed(&mut self, text: &str) {
        for ch in text.chars() {
            if ch.is_whitespace() {
                if !self.buf.is_empty() && !self.buf.ends_with(' ') && !self.buf.ends_with('\n') { self.buf.push(' '); }
            } else { self.buf.push(ch); }
        }
    }
    fn flush(&mut self) {
        let text = clean_text(&self.buf);
        self.buf.clear();
        if text.is_empty() { return; }
        let block = match self.kind {
            Kind::Heading(level) => ReaderBlock::Heading { level, text },
            Kind::Bullet => ReaderBlock::BulletItem(text),
            Kind::Paragraph if self.quote_depth > 0 => ReaderBlock::Quote(text),
            Kind::Paragraph => ReaderBlock::Paragraph(text),
        };
        self.blocks.push(block);
    }
    fn break_block(&mut self) {
        if self.quote_depth > 0 {
            if !self.buf.is_empty() && !self.buf.ends_with('\n') { self.buf.push('\n'); }
        } else {
            self.flush();
            self.kind = Kind::Paragraph;
        }
    }
    fn hard_break(&mut self) {
        while self.buf.ends_with(' ') { self.buf.pop(); }
        if !self.buf.is_empty() && !self.buf.ends_with('\n') { self.buf.push('\n'); }
    }
    fn handle_img(&mut self, attrs: &[(String, String)]) {
        let attr = |key: &str| attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let Some(src) = attr("src").map(str::trim).filter(|s| !s.is_empty()) else { return; };
        let lower = src.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") {
            self.flush();
            self.blocks.push(ReaderBlock::RemoteImagePlaceholder { alt: attr("alt").unwrap_or("").trim().to_string(), src: src.to_string() });
            self.blocked += 1;
        }
    }
    fn handle_start(&mut self, name: &str, attrs: &[(String, String)], self_close: bool) {
        if self.pre {
            if name == "br" { self.code.push('\n'); }
            return;
        }
        let heading = match name { "h1" => Some(1), "h2" => Some(2), "h3" => Some(3), "h4" => Some(4), "h5" => Some(5), "h6" => Some(6), _ => None };
        if let Some(level) = heading {
            self.flush();
            self.kind = Kind::Heading(level);
            if self_close { self.flush(); self.kind = Kind::Paragraph; }
            return;
        }
        match name {
            "pre" => { self.flush(); self.kind = Kind::Paragraph; self.pre = true; self.code.clear(); }
            "blockquote" => { if self.quote_depth == 0 { self.flush(); } self.quote_depth += 1; }
            "li" => { self.flush(); self.kind = Kind::Bullet; }
            "br" => self.hard_break(),
            "img" => self.handle_img(attrs),
            tag if BLOCK_TAGS.contains(&tag) => self.break_block(),
            _ => {}
        }
    }
    fn handle_end(&mut self, name: &str) {
        if self.pre {
            if name == "pre" {
                self.pre = false;
                let code = self.code.trim_matches(|c| c == '\n' || c == '\r').to_string();
                if !code.is_empty() { self.blocks.push(ReaderBlock::CodeBlock(code)); }
            }
            return;
        }
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" => { self.flush(); self.kind = Kind::Paragraph; }
            "blockquote" => {
                if self.quote_depth == 1 { self.flush(); }
                self.quote_depth = self.quote_depth.saturating_sub(1);
            }
            tag if BLOCK_TAGS.contains(&tag) => self.break_block(),
            _ => {}
        }
    }
}
fn clean_text(raw: &str) -> String {
    raw.split('\n').map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}
fn plain_snippet(blocks: &[ReaderBlock]) -> String {
    let text = blocks
        .iter()
        .filter_map(|block| match block {
            ReaderBlock::Paragraph(t) | ReaderBlock::Quote(t) | ReaderBlock::BulletItem(t) | ReaderBlock::CodeBlock(t) => Some(t.as_str()),
            ReaderBlock::Heading { text, .. } => Some(text.as_str()),
            ReaderBlock::RemoteImagePlaceholder { .. } => None,
        })
        .collect::<Vec<_>>()
        .join(" ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
pub fn sanitize_html_to_blocks(html: &str) -> SanitizedBody {
    let mut sanitizer = Sanitizer::new();
    for token in tokenize(html) {
        match token {
            Token::Text(text) => if sanitizer.pre { sanitizer.code.push_str(&text); } else { sanitizer.append_collapsed(&text); },
            Token::Start { name, attrs, self_close } => sanitizer.handle_start(&name, &attrs, self_close),
            Token::End(name) => sanitizer.handle_end(&name),
        }
    }
    sanitizer.flush();
    let blocks = sanitizer.blocks;
    SanitizedBody { plain_snippet: plain_snippet(&blocks), blocks, blocked_remote_images: sanitizer.blocked }
}
