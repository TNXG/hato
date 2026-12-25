#![forbid(unsafe_code)]
mod common;

use std::path::{Path, PathBuf};

use common::{
    sample_account, sample_account_without_server, sample_folder, sample_message, sample_rule,
    sample_tag, sample_draft, ACCOUNT_PERSONAL, ACCOUNT_WORK,
};
use hato_domain::{AppSettings, FilterTab, FolderKind, MessageId};
use hato_store::{MailStore, StoreError};

fn temp_db_path(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "hato-store-{label}-{}-{nanos}.db",
        std::process::id()
    ))
}

fn remove_db_files(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(name));
    }
}

#[test]
fn open_in_memory_starts_empty() {
    let store = MailStore::open_in_memory().expect("open");
    assert!(store.list_accounts().expect("accounts").is_empty());
    assert!(store.list_folders().expect("folders").is_empty());
    assert!(store.list_tags().expect("tags").is_empty());
    assert!(store.list_rules().expect("rules").is_empty());
    assert!(store.list_drafts().expect("drafts").is_empty());
    assert!(store
        .list_messages(None, None, FilterTab::All, "")
        .expect("messages")
        .is_empty());
    assert_eq!(
        store.load_settings().expect("settings"),
        AppSettings::default()
    );
}

#[test]
fn accounts_roundtrip_with_server_config() {
    let store = MailStore::open_in_memory().expect("open");
    let with_server = sample_account(ACCOUNT_PERSONAL);
    let without_server = sample_account_without_server(ACCOUNT_WORK);
    store.upsert_account(&with_server).expect("insert account");
    store
        .upsert_account(&without_server)
        .expect("insert local account");

    let listed = store.list_accounts().expect("accounts");
    assert_eq!(listed, vec![with_server.clone(), without_server.clone()]);
    assert!(listed[0].server.is_some());
    assert!(listed[1].server.is_none());

    let mut edited = with_server.clone();
    edited.display_name = "Updated Name".to_owned();
    edited.email = "updated@example.org".to_owned();
    edited.signature = "新签名".to_owned();
    edited.protocol = hato_domain::ProtocolKind::Jmap;
    edited.server = None;
    store.upsert_account(&edited).expect("update account");
    let listed = store.list_accounts().expect("accounts");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0], edited);
}

#[test]
fn upsert_account_rejects_invalid_without_mutation() {
    let store = MailStore::open_in_memory().expect("open");
    let valid = sample_account(ACCOUNT_PERSONAL);
    store.upsert_account(&valid).expect("insert account");

    let mut blank_name = valid.clone();
    blank_name.display_name = "   ".to_owned();
    assert!(matches!(
        store.upsert_account(&blank_name),
        Err(StoreError::Domain(_))
    ));

    let mut bad_email = sample_account("acc-bad");
    bad_email.email = "not-an-email".to_owned();
    assert!(store.upsert_account(&bad_email).is_err());

    let mut bad_server = sample_account(ACCOUNT_PERSONAL);
    if let Some(server) = bad_server.server.as_mut() {
        server.imap.host = String::new();
    }
    assert!(store.upsert_account(&bad_server).is_err());

    assert_eq!(store.list_accounts().expect("accounts"), vec![valid]);
}

#[test]
fn ensure_default_folders_creates_zero_messages() {
    let store = MailStore::open_in_memory().expect("open");
    let account = sample_account(ACCOUNT_PERSONAL);
    store.upsert_account(&account).expect("insert account");

    store
        .ensure_default_folders(&account.id)
        .expect("default folders");
    let folders = store.list_folders().expect("folders");
    assert_eq!(folders.len(), 6);
    let kinds: Vec<FolderKind> = folders.iter().map(|f| f.kind).collect();
    assert_eq!(
        kinds,
        vec![
            FolderKind::Inbox,
            FolderKind::Starred,
            FolderKind::Drafts,
            FolderKind::Sent,
            FolderKind::Archive,
            FolderKind::Trash,
        ]
    );
    for folder in &folders {
        assert_eq!(folder.account_id.as_ref(), Some(&account.id));
        assert_eq!(folder.unread_count, 0);
    }
    assert!(store
        .list_messages(None, None, FilterTab::All, "")
        .expect("messages")
        .is_empty());

    store
        .ensure_default_folders(&account.id)
        .expect("idempotent");
    assert_eq!(store.list_folders().expect("folders").len(), 6);

    let missing = hato_domain::AccountId::from("acc-missing");
    assert!(matches!(
        store.ensure_default_folders(&missing),
        Err(StoreError::NotFound(_))
    ));
}

#[test]
fn upsert_folder_roundtrip_and_rejects_invalid() {
    let store = MailStore::open_in_memory().expect("open");
    let account = sample_account(ACCOUNT_PERSONAL);
    store.upsert_account(&account).expect("account");
    let folder = sample_folder("inbox", Some(ACCOUNT_PERSONAL), "Inbox", FolderKind::Inbox);
    store.upsert_folder(&folder).expect("insert folder");

    let mut renamed = folder.clone();
    renamed.name = "Primary".to_owned();
    renamed.kind = FolderKind::Custom;
    store.upsert_folder(&renamed).expect("update folder");
    let folders = store.list_folders().expect("folders");
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0], renamed);

    let invalid = sample_folder("", Some(ACCOUNT_PERSONAL), "X", FolderKind::Custom);
    assert!(store.upsert_folder(&invalid).is_err());

    let empty_name = sample_folder("x", Some(ACCOUNT_PERSONAL), " ", FolderKind::Custom);
    assert!(store.upsert_folder(&empty_name).is_err());
}

#[test]
fn delete_account_cascades_folders_messages_and_cursors() {
    let store = common::fixture_store();
    let work = hato_domain::AccountId::from(ACCOUNT_WORK);
    let work_folder = sample_folder("work-inbox", Some(ACCOUNT_WORK), "Inbox", FolderKind::Inbox);
    store.upsert_folder(&work_folder).expect("work folder");
    store
        .save_sync_cursor(&work, "INBOX", 7, 42, 99)
        .expect("cursor");
    store
        .save_sync_cursor(&hato_domain::AccountId::from(ACCOUNT_PERSONAL), "INBOX", 1, 2, 3)
        .expect("other cursor");

    store.delete_account(&work).expect("delete account");
    let accounts = store.list_accounts().expect("accounts");
    assert!(accounts.iter().all(|a| a.id != work));
    assert_eq!(accounts.len(), 1);
    assert!(store
        .list_folders()
        .expect("folders")
        .iter()
        .all(|f| f.account_id.as_ref() != Some(&work)));
    for id in ["m-github-prs", "m-arch-security", "m-rust-wg-notes"] {
        assert!(store
            .get_message(&MessageId::from(id))
            .expect("get")
            .is_none());
    }
    assert!(store
        .list_messages(None, None, FilterTab::All, "openssl")
        .expect("search")
        .is_empty());
    assert!(
        store
            .load_sync_cursor(&work, "INBOX")
            .expect("cursor")
            .is_none()
    );
    assert_eq!(
        store
            .load_sync_cursor(&hato_domain::AccountId::from(ACCOUNT_PERSONAL), "INBOX")
            .expect("other cursor"),
        Some((1, 2, 3))
    );
    assert_eq!(
        store
            .list_messages(None, None, FilterTab::All, "")
            .expect("messages")
            .len(),
        3
    );
    store.delete_account(&work).expect("delete missing idempotent");
}

#[test]
fn file_store_uses_wal_and_persists_across_reopen() {
    let path = temp_db_path("wal");
    let account = sample_account(ACCOUNT_PERSONAL);
    let folder = sample_folder("inbox", Some(ACCOUNT_PERSONAL), "Inbox", FolderKind::Inbox);
    let tag = sample_tag("tag-oss", "开源", "#059669");
    let message = sample_message("m-persist");
    let rule = sample_rule("rule-persist");
    let draft = sample_draft("draft-persist");
    let settings = AppSettings {
        undo_send_secs: 12,
        block_remote_images: false,
        ..AppSettings::default()
    };
    {
        let store = MailStore::open(&path).expect("open file store");
        assert!(store.list_accounts().expect("accounts").is_empty());
        store.upsert_account(&account).expect("account");
        store.upsert_folder(&folder).expect("folder");
        store.upsert_tag(&tag).expect("tag");
        store.upsert_rule(&rule).expect("rule");
        store.upsert_message(&message).expect("message");
        store.save_draft(&draft).expect("draft");
        store.save_settings(&settings).expect("settings");
        store
            .save_sync_cursor(&account.id, "Inbox", 5, 10, 77)
            .expect("cursor");
    }
    let header = std::fs::read(&path).expect("read db header");
    assert_eq!((header[18], header[19]), (2, 2), "expected WAL file format");
    {
        let reopened = MailStore::open(&path).expect("reopen");
        assert_eq!(reopened.list_accounts().expect("accounts"), vec![account.clone()]);
        let folders = reopened.list_folders().expect("folders");
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].id, folder.id);
        assert_eq!(folders[0].kind, folder.kind);
        assert_eq!(folders[0].unread_count, 1);
        assert_eq!(reopened.list_tags().expect("tags"), vec![tag]);
        assert_eq!(reopened.list_rules().expect("rules"), vec![rule]);
        assert_eq!(reopened.list_drafts().expect("drafts"), vec![draft]);
        assert_eq!(reopened.load_settings().expect("settings"), settings);
        assert_eq!(
            reopened.get_message(&MessageId::from("m-persist")).expect("get"),
            Some(message)
        );
        assert_eq!(
            reopened
                .load_sync_cursor(&account.id, "Inbox")
                .expect("cursor"),
            Some((5, 10, 77))
        );
    }
    remove_db_files(&path);
}

#[test]
fn delete_account_removes_folder_messages_even_without_account_column_match() {
    let store = MailStore::open_in_memory().expect("open");
    let owner = sample_account(ACCOUNT_PERSONAL);
    let other = sample_account(ACCOUNT_WORK);
    store.upsert_account(&owner).expect("owner");
    store.upsert_account(&other).expect("other");
    store
        .upsert_folder(&sample_folder("inbox", Some(ACCOUNT_PERSONAL), "Inbox", FolderKind::Inbox))
        .expect("folder");
    let mut message = sample_message("m-orphan");
    message.summary.account_id = hato_domain::AccountId::from("some-legacy-id");
    store.upsert_message(&message).expect("message");

    store.delete_account(&owner.id).expect("delete");
    let orphan = store.get_message(&MessageId::from("m-orphan")).expect("get");
    assert!(orphan.is_none());
    assert!(store.list_folders().expect("folders").is_empty());
    assert_eq!(store.list_accounts().expect("accounts"), vec![other]);
}
