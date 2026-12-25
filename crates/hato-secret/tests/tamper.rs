mod common;

use common::TempDir;
use hato_domain::AccountId;
use hato_secret::{AccountCredentials, FileSecretStore, SecretError, SecretStore};

fn seeded_vault() -> TempDir {
    let dir = TempDir::new();
    let store = FileSecretStore::open(dir.path()).unwrap();
    store
        .set(
            &AccountId::new("acct"),
            &AccountCredentials::Password("sensitive".into()),
        )
        .unwrap();
    dir
}

#[test]
fn flipping_ciphertext_byte_is_rejected() {
    let dir = seeded_vault();
    let path = dir.path().join("hato.vault");
    let mut bytes = std::fs::read(&path).unwrap();
    let index = bytes.len() / 2;
    bytes[index] ^= 0x01;
    std::fs::write(&path, &bytes).unwrap();

    match FileSecretStore::open(dir.path()) {
        Err(SecretError::AuthenticationFailed) => {}
        other => panic!("expected authentication failure, got {other:?}"),
    }
}

#[test]
fn flipping_tag_byte_is_rejected() {
    let dir = seeded_vault();
    let path = dir.path().join("hato.vault");
    let mut bytes = std::fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0x80;
    std::fs::write(&path, &bytes).unwrap();

    match FileSecretStore::open(dir.path()) {
        Err(SecretError::AuthenticationFailed) => {}
        other => panic!("expected authentication failure, got {other:?}"),
    }
}

#[test]
fn truncating_vault_is_rejected() {
    let dir = seeded_vault();
    let path = dir.path().join("hato.vault");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.truncate(bytes.len() - 10);
    std::fs::write(&path, &bytes).unwrap();

    match FileSecretStore::open(dir.path()) {
        Err(SecretError::AuthenticationFailed | SecretError::CorruptVault) => {}
        other => panic!("expected corrupt/auth failure, got {other:?}"),
    }
}

#[test]
fn corrupt_magic_is_rejected() {
    let dir = seeded_vault();
    let path = dir.path().join("hato.vault");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[0] = b'X';
    std::fs::write(&path, &bytes).unwrap();

    match FileSecretStore::open(dir.path()) {
        Err(SecretError::CorruptVault) => {}
        other => panic!("expected corrupt vault error, got {other:?}"),
    }
}

#[test]
fn replacing_master_key_with_wrong_key_is_rejected() {
    let dir = seeded_vault();
    let replacement = [0xABu8; 32];
    std::fs::write(dir.path().join("hato.key"), replacement).unwrap();

    match FileSecretStore::open(dir.path()) {
        Err(SecretError::AuthenticationFailed) => {}
        other => panic!("expected authentication failure, got {other:?}"),
    }
}

#[test]
fn invalid_master_key_length_is_rejected() {
    let dir = seeded_vault();
    std::fs::write(dir.path().join("hato.key"), [0u8; 16]).unwrap();

    match FileSecretStore::open(dir.path()) {
        Err(SecretError::InvalidKeyLength(16)) => {}
        other => panic!("expected invalid key length, got {other:?}"),
    }
}

#[test]
fn reopen_with_same_key_and_cleared_vault_fails_authentication() {
    let dir = seeded_vault();
    let path = dir.path().join("hato.vault");
    std::fs::write(&path, b"not a vault file at all").unwrap();

    match FileSecretStore::open(dir.path()) {
        Err(SecretError::CorruptVault) => {}
        other => panic!("expected corrupt vault error, got {other:?}"),
    }
}
