mod common;

use common::TempDir;
use hato_domain::AccountId;
use hato_secret::{AccountCredentials, FileSecretStore, SecretStore};

#[test]
fn password_and_oauth2_persist_across_reopen() {
    let dir = TempDir::new();
    let password_account = AccountId::new("password-acct");
    let oauth_account = AccountId::new("oauth-acct");
    let password_creds = AccountCredentials::Password("correct horse battery staple".into());
    let oauth_creds = AccountCredentials::OAuth2 {
        access_token: "ya29.access".into(),
        refresh_token: Some("1//refresh".into()),
        expires_at_epoch: Some(1_900_000_123),
    };

    {
        let store = FileSecretStore::open(dir.path()).unwrap();
        assert_eq!(store.get(&password_account).unwrap(), None);
        store.set(&password_account, &password_creds).unwrap();
        store.set(&oauth_account, &oauth_creds).unwrap();
    }

    let reopened = FileSecretStore::open(dir.path()).unwrap();
    assert_eq!(
        reopened.get(&password_account).unwrap(),
        Some(password_creds)
    );
    assert_eq!(reopened.get(&oauth_account).unwrap(), Some(oauth_creds));
}

#[test]
fn delete_persists_across_reopen() {
    let dir = TempDir::new();
    let account = AccountId::new("acct-delete");
    let other = AccountId::new("acct-keep");
    let creds = AccountCredentials::Password("remove-me".into());
    let kept = AccountCredentials::Password("keep-me".into());

    {
        let store = FileSecretStore::open(dir.path()).unwrap();
        store.set(&account, &creds).unwrap();
        store.set(&other, &kept).unwrap();
        store.delete(&account).unwrap();
        assert_eq!(store.get(&account).unwrap(), None);
    }

    let reopened = FileSecretStore::open(dir.path()).unwrap();
    assert_eq!(reopened.get(&account).unwrap(), None);
    assert_eq!(reopened.get(&other).unwrap(), Some(kept));
}

#[test]
fn creates_32_byte_master_key_and_encrypted_vault() {
    let dir = TempDir::new();
    let _store = FileSecretStore::open(dir.path()).unwrap();

    let key = std::fs::read(dir.path().join("hato.key")).unwrap();
    assert_eq!(key.len(), 32);

    let vault = std::fs::read(dir.path().join("hato.vault")).unwrap();
    assert!(!vault.is_empty());
    assert!(
        !vault
            .windows(b"Password".len())
            .any(|window| window == b"Password"),
        "vault must not contain plaintext credentials"
    );
}

#[test]
fn reopens_existing_directory_without_losing_data() {
    let dir = TempDir::new();
    let account = AccountId::new("nested");
    let creds = AccountCredentials::OAuth2 {
        access_token: "token".into(),
        refresh_token: None,
        expires_at_epoch: None,
    };
    let store = FileSecretStore::open(dir.path()).unwrap();
    store.set(&account, &creds).unwrap();
    drop(store);

    let first_key = std::fs::read(dir.path().join("hato.key")).unwrap();
    let reopened = FileSecretStore::open(dir.path()).unwrap();
    let second_key = std::fs::read(dir.path().join("hato.key")).unwrap();
    assert_eq!(first_key, second_key);
    assert_eq!(reopened.get(&account).unwrap(), Some(creds));
}

#[cfg(unix)]
#[test]
fn key_and_vault_have_owner_only_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new();
    let account = AccountId::new("perm-acct");
    let store = FileSecretStore::open(dir.path()).unwrap();
    store
        .set(&account, &AccountCredentials::Password("secret".into()))
        .unwrap();

    for name in ["hato.key", "hato.vault"] {
        let metadata = std::fs::metadata(dir.path().join(name)).unwrap();
        let mode = metadata.permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{name} should be 0o600, got {mode:o}");
    }

    drop(store);
    let reopened = FileSecretStore::open(dir.path()).unwrap();
    assert!(reopened.get(&account).unwrap().is_some());
    for name in ["hato.key", "hato.vault"] {
        let metadata = std::fs::metadata(dir.path().join(name)).unwrap();
        let mode = metadata.permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{name} after reopen should be 0o600");
    }
}
