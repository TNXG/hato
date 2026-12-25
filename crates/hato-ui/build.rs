//! Embed local OAuth application credentials from `_config.toml` at build time.
//!
//! Values are encrypted before being passed to `rustc` as compile-time env values
//! and decrypted at runtime. This obscures the public client configuration in the
//! binary; native OAuth clients cannot keep a secret from a determined reverse
//! engineer because the decryption key ships with the application.

use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

const EMBED_KEY: &[u8; 32] = b"hato-ui-oauth-embedded-key-v1!!!";
const CHUNK: usize = 32;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let config_path = manifest_dir.join("../../_config.toml");
    println!("cargo:rerun-if-changed={}", config_path.display());
    let values = fs::read_to_string(&config_path)
        .map(|source| {
            parse(&source).unwrap_or_else(|error| panic!("invalid _config.toml: {error}"))
        })
        .unwrap_or_default();
    for (section, key, env_name) in [
        ("google", "client_id", "HATO_GOOGLE_CLIENT_ID"),
        ("google", "client_secret", "HATO_GOOGLE_CLIENT_SECRET"),
        ("microsoft", "client_id", "HATO_MICROSOFT_CLIENT_ID"),
        ("microsoft", "client_secret", "HATO_MICROSOFT_CLIENT_SECRET"),
        ("fastmail", "client_id", "HATO_FASTMAIL_CLIENT_ID"),
        ("fastmail", "client_secret", "HATO_FASTMAIL_CLIENT_SECRET"),
    ] {
        let value = values
            .get(&(section.to_owned(), key.to_owned()))
            .cloned()
            .or_else(|| env::var(env_name).ok());
        if let Some(value) = value
            && !value.trim().is_empty()
        {
            let encrypted = encrypt(value.as_bytes());
            println!("cargo:rustc-env={env_name}_ENC={}", hex(&encrypted));
        }
    }
}

fn encrypt(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for (index, chunk) in data.chunks(CHUNK).enumerate() {
        let mut hasher = Sha256::new();
        hasher.update(EMBED_KEY);
        hasher.update([0u8; 16]);
        hasher.update((index as u64).to_be_bytes());
        let block = hasher.finalize();
        for (byte, mask) in chunk.iter().zip(block.iter()) {
            out.push(byte ^ mask);
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn parse(source: &str) -> Result<BTreeMap<(String, String), String>, String> {
    let mut values = BTreeMap::new();
    let mut section = String::new();
    for (index, raw) in source.lines().enumerate() {
        let number = index + 1;
        let mut comment = None;
        scan_line(raw, &mut comment).map_err(|error| format!("line {number}: {error}"))?;
        let line = raw[..comment.unwrap_or(raw.len())].trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            section = name.trim().to_ascii_lowercase();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("line {number}: expected key = value"));
        };
        let value = parse_string(value.trim(), number)?;
        values.insert(
            (section.clone(), key.trim().to_ascii_lowercase()),
            value,
        );
    }
    Ok(values)
}

fn scan_line(line: &str, comment: &mut Option<usize>) -> Result<(), &'static str> {
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if let Some(delimiter) = quote {
            if delimiter == '"' {
                if escaped {
                    escaped = false;
                    continue;
                }
                if ch == '\\' {
                    escaped = true;
                    continue;
                }
            }
            if ch == delimiter {
                quote = None;
            }
        } else if ch == '#' {
            *comment = Some(index);
            break;
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
        }
    }
    if quote.is_some() {
        return Err("unterminated quote");
    }
    Ok(())
}

fn parse_string(raw: &str, line_number: usize) -> Result<String, String> {
    if raw.starts_with('\'') && raw.ends_with('\'') && raw.len() >= 2 {
        return Ok(raw[1..raw.len() - 1].to_owned());
    }
    if !(raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2) {
        return Err(format!("line {line_number}: expected a quoted string"));
    }
    let mut out = String::new();
    let mut chars = raw[1..raw.len() - 1].chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let Some(escaped) = chars.next() else {
            return Err(format!("line {line_number}: dangling escape"));
        };
        match escaped {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            other => {
                return Err(format!("line {line_number}: unsupported escape \\{other}"));
            }
        }
    }
    Ok(out)
}
