//! Build-time OAuth application credentials decrypted on first use.
//!
//! `build.rs` encrypts values from `_config.toml` with a SHA-256 counter-mode
//! keystream. The key is compiled into the binary, so this obscures public
//! client configuration but is not a secret-protection boundary.
use std::sync::LazyLock;

use hato_domain::ProviderPresetId;
use sha2::{Digest, Sha256};

const EMBED_KEY: &[u8; 32] = b"hato-ui-oauth-embedded-key-v1!!!";
const CHUNK: usize = 32;

struct BuiltinCredentials {
    google_id: Option<String>,
    google_secret: Option<String>,
    microsoft_id: Option<String>,
    microsoft_secret: Option<String>,
    fastmail_id: Option<String>,
    fastmail_secret: Option<String>,
}

static CREDENTIALS: LazyLock<BuiltinCredentials> = LazyLock::new(|| BuiltinCredentials {
    google_id: decrypt_env(option_env!("HATO_GOOGLE_CLIENT_ID_ENC")),
    google_secret: decrypt_env(option_env!("HATO_GOOGLE_CLIENT_SECRET_ENC")),
    microsoft_id: decrypt_env(option_env!("HATO_MICROSOFT_CLIENT_ID_ENC")),
    microsoft_secret: decrypt_env(option_env!("HATO_MICROSOFT_CLIENT_SECRET_ENC")),
    fastmail_id: decrypt_env(option_env!("HATO_FASTMAIL_CLIENT_ID_ENC")),
    fastmail_secret: decrypt_env(option_env!("HATO_FASTMAIL_CLIENT_SECRET_ENC")),
});

/// Decrypted OAuth desktop client id for `preset`, if embedded at build time.
pub fn builtin_oauth_client_id(preset: ProviderPresetId) -> Option<&'static str> {
    let credentials = &*CREDENTIALS;
    match preset {
        ProviderPresetId::Gmail => credentials.google_id.as_deref(),
        ProviderPresetId::Outlook => credentials.microsoft_id.as_deref(),
        ProviderPresetId::Fastmail => credentials.fastmail_id.as_deref(),
        _ => None,
    }
}

/// Decrypted OAuth desktop client secret for `preset`, if embedded at build time.
pub fn builtin_oauth_client_secret(preset: ProviderPresetId) -> Option<&'static str> {
    let credentials = &*CREDENTIALS;
    match preset {
        ProviderPresetId::Gmail => credentials.google_secret.as_deref(),
        ProviderPresetId::Outlook => credentials.microsoft_secret.as_deref(),
        ProviderPresetId::Fastmail => credentials.fastmail_secret.as_deref(),
        _ => None,
    }
}

fn decrypt_env(encoded: Option<&str>) -> Option<String> {
    let encoded = encoded?;
    if encoded.is_empty() {
        return None;
    }
    let data = decode_hex(encoded)?;
    let plain = decrypt(&data);
    let text = String::from_utf8(plain).ok()?;
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn decrypt(data: &[u8]) -> Vec<u8> {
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

fn decode_hex(encoded: &str) -> Option<Vec<u8>> {
    if encoded.len() % 2 != 0 {
        return None;
    }
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let (pairs, _) = bytes.as_chunks::<2>();
    for pair in pairs {
        let high = hex_digit(pair[0])?;
        let low = hex_digit(pair[1])?;
        out.push((high << 4) | low);
    }
    Some(out)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
