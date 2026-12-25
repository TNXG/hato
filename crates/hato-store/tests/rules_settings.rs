#![forbid(unsafe_code)]
mod common;

use common::{
    fixture_store, folder_unread, sample_account, sample_draft, sample_folder, sample_message,
    sample_rule, sample_tag, ACCOUNT_PERSONAL,
};
use hato_domain::{
    AppSettings, Density, DesktopLayout, EmailAddress, FilterAction, FolderId, FolderKind,
    MatchMode, MessageId, RuleId, ThemeMode,
};
use hato_store::{MailStore, StoreError};
use std::path::{Path, PathBuf};

fn temp_db(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "hato-store-{name}-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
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
fn seeded_rules_are_valid_and_roundtrip() {
    let store = fixture_store();
    let rules = store.list_rules().expect("rules");
    assert_eq!(rules.len(), 4);
    assert_eq!(rules[0].id, RuleId::from("rule-github-notch"));
    assert_eq!(rules[0].hit_count, 18);
    assert!(rules[0].apply_on_receive);
    assert!(!rules[0].apply_on_sent);
    for rule in &rules {
        rule.validate().expect("seeded rule valid");
    }
}

#[test]
fn rules_upsert_update_delete_and_increment() {
    let store = fixture_store();
    let custom = sample_rule("rule-custom");
    store.upsert_rule(&custom).expect("insert rule");
    let rules = store.list_rules().expect("list rules");
    assert_eq!(rules.len(), 5);
    let stored = rules
        .iter()
        .find(|r| r.id == custom.id)
        .expect("custom rule present");
    assert_eq!(stored, &custom);

    let mut edited = custom.clone();
    edited.name = "Edited custom rule".to_owned();
    edited.enabled = false;
    edited.match_mode = MatchMode::All;
    edited.actions = vec![FilterAction::Star];
    edited.apply_on_sent = true;
    edited.hit_count = 9;
    store.upsert_rule(&edited).expect("update rule");
    let rules = store.list_rules().expect("list after update");
    assert_eq!(rules.len(), 5);
    let stored = rules
        .iter()
        .find(|r| r.id == edited.id)
        .expect("edited rule present");
    assert_eq!(stored, &edited);

    store
        .increment_rule_hit(&edited.id)
        .expect("increment hit");
    store
        .increment_rule_hit(&edited.id)
        .expect("increment hit again");
    let reloaded = store
        .list_rules()
        .expect("list")
        .into_iter()
        .find(|r| r.id == edited.id)
        .expect("present");
    assert_eq!(reloaded.hit_count, 11);

    store.delete_rule(&edited.id).expect("delete rule");
    assert_eq!(store.list_rules().expect("list").len(), 4);
    store
        .delete_rule(&RuleId::from("rule-never-existed"))
        .expect("delete missing is idempotent");

    let missing = RuleId::from("rule-missing");
    assert!(matches!(
        store.increment_rule_hit(&missing),
        Err(StoreError::NotFound(_))
    ));
}

#[test]
fn invalid_rule_is_rejected_without_mutating_store() {
    let store = fixture_store();
    let mut broken = sample_rule("rule-broken");
    broken.conditions.clear();
    assert!(store.upsert_rule(&broken).is_err());
    assert_eq!(store.list_rules().expect("rules").len(), 4);

    let mut broken_action = sample_rule("rule-broken-2");
    broken_action.actions = vec![FilterAction::MoveToFolder(FolderId::from("  "))];
    assert!(store.upsert_rule(&broken_action).is_err());
    assert_eq!(store.list_rules().expect("rules").len(), 4);
}

#[test]
fn drafts_save_update_list_and_validate() {
    let store = fixture_store();
    assert!(store.list_drafts().expect("drafts").is_empty());

    let first = sample_draft("draft-1");
    store.save_draft(&first).expect("save draft");
    assert_eq!(store.list_drafts().expect("drafts"), vec![first.clone()]);

    let mut edited = first.clone();
    edited.subject = "Re: 改成周日下午".to_owned();
    edited.body_markdown = "周日两点也可以。".to_owned();
    edited.pgp_encrypt = true;
    edited.attachments.clear();
    store.save_draft(&edited).expect("update draft");
    let drafts = store.list_drafts().expect("drafts");
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0], edited);

    let second = sample_draft("draft-2");
    store.save_draft(&second).expect("save second draft");
    let drafts = store.list_drafts().expect("drafts");
    assert_eq!(drafts.len(), 2);
    assert_eq!(drafts[0].id, "draft-1");
    assert_eq!(drafts[1].id, "draft-2");

    let mut broken = sample_draft("draft-broken");
    broken.to = vec![EmailAddress::new(None, "not-an-address")];
    assert!(store.save_draft(&broken).is_err());
    assert_eq!(store.list_drafts().expect("drafts").len(), 2);
    assert!(store
        .list_drafts()
        .expect("drafts")
        .iter()
        .all(|d| d.id != "draft-broken"));
}

#[test]
fn settings_default_save_roundtrip_and_validation() {
    let store = fixture_store();
    assert_eq!(
        store.load_settings().expect("default"),
        AppSettings::default()
    );

    let custom = AppSettings {
        theme: ThemeMode::GraphiteSeal,
        density: Density::Compact,
        layout: DesktopLayout::HorizontalTable,
        block_remote_images: false,
        undo_send_secs: 20,
        sidebar_collapsed: true,
        oauth_sync_preference: hato_domain::OAuthSyncPreference::Http,
    };
    store.save_settings(&custom).expect("save settings");
    assert_eq!(store.load_settings().expect("load"), custom);

    let replacement = AppSettings {
        theme: ThemeMode::WashiLight,
        density: Density::Spacious,
        undo_send_secs: AppSettings::MAX_UNDO_SEND_SECS,
        ..custom.clone()
    };
    store.save_settings(&replacement).expect("save replacement");
    assert_eq!(store.load_settings().expect("load"), replacement);

    let invalid = AppSettings {
        undo_send_secs: AppSettings::MAX_UNDO_SEND_SECS + 1,
        ..replacement.clone()
    };
    assert!(store.save_settings(&invalid).is_err());
    assert_eq!(store.load_settings().expect("unchanged"), replacement);
}

#[test]
fn stored_data_roundtrips_across_reopen() {
    let path = temp_db("settings");
    let custom = AppSettings {
        theme: ThemeMode::SumiDark,
        density: Density::Compact,
        layout: DesktopLayout::ThreePane,
        block_remote_images: true,
        undo_send_secs: 12,
        sidebar_collapsed: true,
        oauth_sync_preference: hato_domain::OAuthSyncPreference::ImapSmtp,
    };
    let draft = sample_draft("draft-persist");
    let rule = sample_rule("rule-persist");
    let account = sample_account(ACCOUNT_PERSONAL);
    let folder = sample_folder("inbox", Some(ACCOUNT_PERSONAL), "Inbox", FolderKind::Inbox);
    let tag = sample_tag("tag-oss", "开源", "#059669");
    let message = sample_message("m-persist");
    {
        let store = MailStore::open(&path).expect("open");
        store.upsert_account(&account).expect("account");
        store.upsert_folder(&folder).expect("folder");
        store.upsert_tag(&tag).expect("tag");
        store.save_settings(&custom).expect("save settings");
        store.save_draft(&draft).expect("save draft");
        store.upsert_rule(&rule).expect("save rule");
        store.upsert_message(&message).expect("message");
        store
            .set_read(&MessageId::from("m-persist"), true)
            .expect("message exists");
    }
    {
        let store = MailStore::open(&path).expect("reopen");
        assert_eq!(store.load_settings().expect("load"), custom);
        assert_eq!(store.list_drafts().expect("drafts"), vec![draft]);
        assert!(store
            .list_rules()
            .expect("rules")
            .iter()
            .any(|r| r.id == rule.id));
        assert_eq!(folder_unread(&store, "inbox"), 0);
        assert_eq!(
            store.list_accounts().expect("accounts"),
            vec![account]
        );
    }
    remove_db_files(&path);
}

#[test]
fn legacy_settings_json_loads_and_switches_persist_across_reopen() {
    let path = temp_db("legacy-settings");
    drop(MailStore::open(&path).expect("create schema"));
    let legacy_json = r#"{
        "theme": "washi_light",
        "layout": "three_pane",
        "block_remote_images": false,
        "undo_send_secs": 9,
        "sidebar_collapsed": true
    }"#;
    {
        let conn = rusqlite::Connection::open(&path).expect("raw open");
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params!["app_settings", legacy_json],
        )
        .expect("seed legacy settings");
    }
    let switched = AppSettings {
        theme: ThemeMode::CleanLight,
        density: Density::Compact,
        layout: DesktopLayout::HorizontalTable,
        block_remote_images: true,
        undo_send_secs: 3,
        sidebar_collapsed: false,
        oauth_sync_preference: hato_domain::OAuthSyncPreference::Http,
    };
    {
        let store = MailStore::open(&path).expect("open legacy");
        let legacy = store.load_settings().expect("load legacy");
        assert_eq!(legacy.theme, ThemeMode::WashiLight);
        assert_eq!(legacy.density, Density::Spacious);
        assert_eq!(legacy.layout, DesktopLayout::ThreePane);
        assert!(!legacy.block_remote_images);
        assert_eq!(legacy.undo_send_secs, 9);
        assert!(legacy.sidebar_collapsed);

        store.save_settings(&switched).expect("switch settings");
        let invalid = AppSettings {
            theme: ThemeMode::GraphiteSeal,
            density: Density::Compact,
            undo_send_secs: AppSettings::MAX_UNDO_SEND_SECS + 1,
            ..switched.clone()
        };
        assert!(matches!(
            store.save_settings(&invalid),
            Err(StoreError::Domain(hato_domain::DomainError::InvalidSettings(_)))
        ));
        assert_eq!(store.load_settings().expect("unchanged"), switched);
    }
    {
        let reopened = MailStore::open(&path).expect("reopen");
        assert_eq!(reopened.load_settings().expect("reloaded"), switched);
    }
    remove_db_files(&path);
}
