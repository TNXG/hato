//! Authenticated encryption for the local secret vault.
//!
//! Plaintext is encrypted with a SHA-256 counter-mode keystream derived from the
//! master key and a random per-write nonce. Integrity is protected by an
//! HMAC-SHA256 tag over the full header, nonce, and ciphertext.

use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::SecretError;

const MAGIC: &[u8; 8] = b"HATOVLT1";
const NONCE_LEN: usize = 16;
const TAG_LEN: usize = 32;
const KEY_LEN: usize = 32;
const HMAC_BLOCK: usize = 64;

fn derive_key(master: &[u8; KEY_LEN], label: &[u8]) -> [u8; KEY_LEN] {
    let mut hasher = Sha256::new();
    hasher.update(label);
    hasher.update(master);
    let digest = hasher.finalize();
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&digest);
    key
}

fn derive_keys(master: &[u8; KEY_LEN]) -> ([u8; KEY_LEN], [u8; KEY_LEN]) {
    (
        derive_key(master, b"hato-vault-encryption-key-v1"),
        derive_key(master, b"hato-vault-authentication-key-v1"),
    )
}

fn xor_keystream(key: &[u8; KEY_LEN], nonce: &[u8; NONCE_LEN], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for (index, chunk) in data.chunks(KEY_LEN).enumerate() {
        let mut hasher = Sha256::new();
        hasher.update(key);
        hasher.update(nonce);
        hasher.update((index as u64).to_be_bytes());
        let block = hasher.finalize();
        for (byte, mask) in chunk.iter().zip(block.iter()) {
            out.push(byte ^ mask);
        }
    }
    out
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; TAG_LEN] {
    let mut key_block = [0u8; HMAC_BLOCK];
    if key.len() > HMAC_BLOCK {
        let digest = Sha256::digest(key);
        key_block[..digest.len()].copy_from_slice(&digest);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut inner_pad = [0u8; HMAC_BLOCK];
    let mut outer_pad = [0u8; HMAC_BLOCK];
    for (index, byte) in key_block.iter().enumerate() {
        inner_pad[index] = byte ^ 0x36;
        outer_pad[index] = byte ^ 0x5c;
    }

    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(data);
    let inner_digest = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_digest);
    let digest = outer.finalize();
    let mut tag = [0u8; TAG_LEN];
    tag.copy_from_slice(&digest);
    tag
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

/// Encrypts `plaintext` into `MAGIC || nonce || ciphertext || tag`.
pub fn encrypt(master: &[u8; KEY_LEN], plaintext: &[u8]) -> Result<Vec<u8>, SecretError> {
    let (enc_key, mac_key) = derive_keys(master);
    let mut nonce = [0u8; NONCE_LEN];
    OsRng
        .try_fill_bytes(&mut nonce)
        .map_err(|_| SecretError::Randomness)?;

    let ciphertext = xor_keystream(&enc_key, &nonce, plaintext);
    let mut blob = Vec::with_capacity(MAGIC.len() + NONCE_LEN + ciphertext.len() + TAG_LEN);
    blob.extend_from_slice(MAGIC);
    blob.extend_from_slice(&nonce);
    blob.extend_from_slice(&ciphertext);

    let tag = hmac_sha256(&mac_key, &blob);
    blob.extend_from_slice(&tag);
    Ok(blob)
}

/// Verifies the authentication tag and decrypts a vault blob.
pub fn decrypt(master: &[u8; KEY_LEN], blob: &[u8]) -> Result<Vec<u8>, SecretError> {
    let (enc_key, mac_key) = derive_keys(master);
    let minimum = MAGIC.len() + NONCE_LEN + TAG_LEN;
    if blob.len() < minimum || &blob[..MAGIC.len()] != MAGIC {
        return Err(SecretError::CorruptVault);
    }

    let tag_start = blob.len() - TAG_LEN;
    let expected = hmac_sha256(&mac_key, &blob[..tag_start]);
    if !constant_time_eq(&expected, &blob[tag_start..]) {
        return Err(SecretError::AuthenticationFailed);
    }

    let nonce_start = MAGIC.len();
    let nonce_end = nonce_start + NONCE_LEN;
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(&blob[nonce_start..nonce_end]);
    Ok(xor_keystream(&enc_key, &nonce, &blob[nonce_end..tag_start]))
}
