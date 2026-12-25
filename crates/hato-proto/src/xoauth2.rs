//! SASL payload encoders for RFC 7628 XOAUTH2 and RFC 4616 PLAIN.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// Encode the RFC 7628 `user=...^Aauth=Bearer ...^A^A` payload as base64.
pub fn encode_xoauth2(user: &str, access_token: &str) -> String {
    let payload = format!("user={user}\x01auth=Bearer {access_token}\x01\x01");
    STANDARD.encode(payload.as_bytes())
}

/// Encode the RFC 4616 `\0user\0password` PLAIN payload as base64.
pub fn encode_auth_plain(user: &str, password: &str) -> String {
    let mut payload = Vec::with_capacity(user.len() + password.len() + 2);
    payload.push(0);
    payload.extend_from_slice(user.as_bytes());
    payload.push(0);
    payload.extend_from_slice(password.as_bytes());
    STANDARD.encode(payload)
}
