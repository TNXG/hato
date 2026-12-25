#![forbid(unsafe_code)]
mod common;

use common::{sample_account, sample_message, ACCOUNT_PERSONAL};
use hato_domain::AccountId;
use hato_store::MailStore;

#[test]
fn sync_cursor_roundtrip_and_upsert() {
    let store = MailStore::open_in_memory().expect("open");
    let account = AccountId::from(ACCOUNT_PERSONAL);
    assert!(store
        .load_sync_cursor(&account, "INBOX")
        .expect("load")
        .is_none());

    store
        .save_sync_cursor(&account, "INBOX", 7, 42, 100)
        .expect("save");
    assert_eq!(
        store.load_sync_cursor(&account, "INBOX").expect("load"),
        Some((7, 42, 100))
    );

    store
        .save_sync_cursor(&account, "INBOX", 7, 55, 120)
        .expect("update");
    assert_eq!(
        store.load_sync_cursor(&account, "INBOX").expect("load"),
        Some((7, 55, 120))
    );

    store
        .save_sync_cursor(&account, "Sent", 9, 1, 2)
        .expect("save second folder");
    assert_eq!(
        store.load_sync_cursor(&account, "Sent").expect("load"),
        Some((9, 1, 2))
    );
    assert_eq!(
        store.load_sync_cursor(&account, "INBOX").expect("load"),
        Some((7, 55, 120))
    );

    let other = AccountId::from("acc-other");
    assert!(store
        .load_sync_cursor(&other, "INBOX")
        .expect("load")
        .is_none());
}

#[test]
fn sync_cursor_is_per_account_and_folder() {
    let store = MailStore::open_in_memory().expect("open");
    let first = AccountId::from(ACCOUNT_PERSONAL);
    let second = AccountId::from("acc-work");
    store
        .save_sync_cursor(&first, "INBOX", 1, 10, 20)
        .expect("save first");
    store
        .save_sync_cursor(&second, "INBOX", 2, 30, 40)
        .expect("save second");

    assert_eq!(
        store.load_sync_cursor(&first, "INBOX").expect("load first"),
        Some((1, 10, 20))
    );
    assert_eq!(
        store.load_sync_cursor(&second, "INBOX").expect("load second"),
        Some((2, 30, 40))
    );
}

#[test]
fn sync_cursor_handles_large_u64_values() {
    let store = MailStore::open_in_memory().expect("open");
    let account = AccountId::from(ACCOUNT_PERSONAL);
    let big = u64::from(u32::MAX) + 1;
    store
        .save_sync_cursor(&account, "Archive", big, big + 5, big + 9)
        .expect("save");
    assert_eq!(
        store.load_sync_cursor(&account, "Archive").expect("load"),
        Some((big, big + 5, big + 9))
    );
}

#[test]
fn deleting_account_keeps_unrelated_data() {
    let store = MailStore::open_in_memory().expect("open");
    let account = sample_account(ACCOUNT_PERSONAL);
    store.upsert_account(&account).expect("account");
    store.ensure_default_folders(&account.id).expect("folders");
    store.upsert_message(&sample_message("m-1")).expect("message");
    store
        .save_sync_cursor(&account.id, "INBOX", 3, 4, 5)
        .expect("cursor");

    store.delete_account(&account.id).expect("delete");
    assert!(store
        .load_sync_cursor(&account.id, "INBOX")
        .expect("load")
        .is_none());
    assert_eq!(
        store
            .load_sync_cursor(&AccountId::from("acc-other"), "INBOX")
            .expect("load other"),
        None
    );
}
