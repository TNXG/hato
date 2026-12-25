mod common;

use std::sync::Arc;

use hato_domain::AccountId;
use hato_secret::{AccountCredentials, MemorySecretStore, SecretStore};

#[test]
fn password_round_trip_and_overwrite() {
    let store = MemorySecretStore::new();
    let account = AccountId::new("acct-1");

    assert_eq!(store.get(&account).unwrap(), None);

    let first = AccountCredentials::Password("hunter2".into());
    store.set(&account, &first).unwrap();
    assert_eq!(store.get(&account).unwrap(), Some(first));

    let second = AccountCredentials::Password("app-password".into());
    store.set(&account, &second).unwrap();
    assert_eq!(store.get(&account).unwrap(), Some(second));
}

#[test]
fn oauth2_round_trip() {
    let store = MemorySecretStore::new();
    let account = AccountId::new("oauth-account");
    let creds = AccountCredentials::OAuth2 {
        access_token: "access-token-value".into(),
        refresh_token: Some("refresh-token-value".into()),
        expires_at_epoch: Some(1_800_000_000),
    };

    store.set(&account, &creds).unwrap();
    assert_eq!(store.get(&account).unwrap(), Some(creds));
}

#[test]
fn delete_removes_entry_and_is_idempotent() {
    let store = MemorySecretStore::new();
    let account = AccountId::new("acct-delete");
    store
        .set(&account, &AccountCredentials::Password("secret".into()))
        .unwrap();

    store.delete(&account).unwrap();
    assert_eq!(store.get(&account).unwrap(), None);
    store.delete(&account).unwrap();
    assert_eq!(store.get(&account).unwrap(), None);
}

#[test]
fn concurrent_writes_are_isolated_per_account() {
    let store = Arc::new(MemorySecretStore::new());
    let handles: Vec<_> = (0..8)
        .map(|index| {
            let store = Arc::clone(&store);
            std::thread::spawn(move || {
                let account = AccountId::new(format!("acct-{index}"));
                let creds = AccountCredentials::Password(format!("secret-{index}"));
                store.set(&account, &creds).unwrap();
                assert_eq!(store.get(&account).unwrap(), Some(creds));
            })
        })
        .collect();

    for handle in handles {
        handle.join().unwrap();
    }

    for index in 0..8 {
        let account = AccountId::new(format!("acct-{index}"));
        assert_eq!(
            store.get(&account).unwrap(),
            Some(AccountCredentials::Password(format!("secret-{index}")))
        );
    }
}
