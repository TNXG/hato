#![allow(dead_code)]
#![forbid(unsafe_code)]

#[path = "../src/controller.rs"]
mod controller;
#[path = "../src/controller_effects.rs"]
mod controller_effects;
#[path = "../src/sync_auth.rs"]
mod sync_auth;
#[path = "../src/sync_worker.rs"]
mod sync_worker;
mod common;

use common::{add_account, message, remote_account, simple_draft, temp_dir};
use controller::HatoController;
use hato_domain::{AccountId, Density, FilterTab, FolderId, MessageId, SyncState, ThemeMode};
use hato_proto::{DeltaBatch, SyncCursor};
use hato_secret::AccountCredentials;
use hato_ui::model::onboarding::set_edit_text;
use hato_ui::{OnboardingStep, Route, UiEffect};
use sync_worker::SyncEvent;

fn connect_state(can_cancel: bool) -> (HatoController, hato_ui::AppState) {
    let controller = HatoController::open_in_memory().expect("open store");
    let mut state = controller.hydrate().expect("hydrate");
    if can_cancel {
        state.open_onboarding(true);
    } else {
        state.open_onboarding(false);
        state.start_onboarding_setup();
        state.open_onboarding_connect();
    }
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    set_edit_text(&mut state.onboarding.email, "lin.zhixia@fastmail.com");
    state.on_onboarding_email_changed();
    set_edit_text(&mut state.onboarding.password, "app-password");
    set_edit_text(&mut state.onboarding.oauth_client_secret, "client-secret");
    (controller, state)
}

#[test]
fn login_succeeded_saves_account_folders_and_starts_inbox_sync() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    let mut state = controller.hydrate().expect("hydrate");
    assert_eq!(state.active_route, Route::Onboarding);
    let account = remote_account("acc-lin", "lin@example.com");
    controller
        .apply_sync_event(&mut state, SyncEvent::LoginSucceeded { account })
        .expect("apply login succeeded");
    assert_eq!(controller.store().list_accounts().unwrap().len(), 1);
    assert_eq!(controller.store().list_folders().unwrap().len(), 6);
    assert_eq!(state.active_route, Route::Mail);
    assert!(!state.onboarding.can_cancel);
    assert!(matches!(state.sync_state, SyncState::Syncing { .. }));
    assert_eq!(
        state.selected_folder.as_ref().map(|id| id.as_str()),
        Some("acc-lin-inbox")
    );
    assert_eq!(state.accounts.len(), 1);
}

#[test]
fn poll_background_drains_and_applies_all_sync_events() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    let mut state = controller.hydrate().expect("hydrate");
    assert!(!controller.poll_background(&mut state).unwrap());

    controller.worker.queue_event(SyncEvent::OAuthUrlReady("https://auth.example".into()));
    assert!(controller.poll_background(&mut state).unwrap());
    assert_eq!(
        state.sync_state,
        SyncState::WaitingOAuth { auth_url: "https://auth.example".into() }
    );

    controller.worker.queue_event(SyncEvent::LoginFailed("bad password".into()));
    assert!(controller.poll_background(&mut state).unwrap());
    assert_eq!(state.sync_state, SyncState::Error("bad password".into()));
    assert_eq!(state.status_notice.as_deref(), Some("bad password"));

    let account = remote_account("acc-1", "lin@example.com");
    controller.store().upsert_account(&account).unwrap();
    controller.store().ensure_default_folders(&account.id).unwrap();
    let detail = message(&account.id, &FolderId::from("acc-1-inbox"), "m-1", "Synced");
    let batch = DeltaBatch::new(vec![detail], vec![], SyncCursor::new(1, 42, 42));
    controller.worker.queue_event(SyncEvent::SyncCompleted {
        account_id: account.id.clone(),
        folder_name: "INBOX".into(),
        folder_id: FolderId::from("acc-1-inbox"),
        folders: vec![],
        batch,
    });
    assert!(controller.poll_background(&mut state).unwrap());
    assert!(controller.store().get_message(&MessageId::from("m-1")).unwrap().is_some());
    assert_eq!(
        controller.store().load_sync_cursor(&account.id, "INBOX").unwrap(),
        Some((1, 42, 42))
    );
    assert_eq!(state.sync_state, SyncState::Idle);
    assert!(state.status_notice.as_deref().unwrap().contains("已同步 1 封"));

    controller.worker.queue_event(SyncEvent::SyncFailed {
        account_id: account.id.clone(),
        message: "imap down".into(),
    });
    assert!(controller.poll_background(&mut state).unwrap());
    assert_eq!(state.sync_state, SyncState::Error("imap down".into()));

    controller.worker.queue_event(SyncEvent::SendSucceeded {
        draft: simple_draft(&account.id, "draft-sync"),
        raw_len: 321,
    });
    assert!(controller.poll_background(&mut state).unwrap());
    assert_eq!(state.sync_state, SyncState::Idle);
    assert_eq!(state.status_notice.as_deref(), Some("已发送"));
    let sent = controller
        .store()
        .list_messages(Some(&FolderId::from("acc-1-sent")), None, FilterTab::All, "")
        .unwrap();
    assert!(sent.iter().any(|m| m.id == MessageId::from("sent-draft-sync")));
    let stored = controller.store().get_message(&MessageId::from("sent-draft-sync")).unwrap().unwrap();
    assert_eq!(stored.summary.size_bytes, 321);

    controller.worker.queue_event(SyncEvent::SendFailed("smtp down".into()));
    assert!(controller.poll_background(&mut state).unwrap());
    assert_eq!(state.sync_state, SyncState::Error("smtp down".into()));
    assert_eq!(state.status_notice.as_deref(), Some("smtp down"));
}

#[test]
fn remove_account_effect_deletes_store_and_secret_and_returns_to_onboarding() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    let account = remote_account("acc-1", "lin@example.com");
    controller.store().upsert_account(&account).unwrap();
    controller.store().ensure_default_folders(&account.id).unwrap();
    controller
        .worker
        .secret_store()
        .set(&account.id, &AccountCredentials::Password("secret".into()))
        .unwrap();
    let mut state = controller.hydrate().expect("hydrate");
    assert_eq!(state.active_route, Route::Mail);
    state.queue_effect(UiEffect::RemoveAccount(account.id.clone()));
    controller.drain_effects(&mut state).expect("drain");
    assert!(controller.store().list_accounts().unwrap().is_empty());
    assert!(controller.store().list_folders().unwrap().is_empty());
    assert!(controller.worker.secret_store().get(&account.id).unwrap().is_none());
    assert_eq!(state.active_route, Route::Onboarding);
    assert_eq!(state.onboarding.step, OnboardingStep::Welcome);
    assert!(!state.onboarding.connected);
    assert!(!state.onboarding.can_cancel);
    assert_eq!(state.sync_state, SyncState::Idle);
    assert!(state.accounts.is_empty());
}

#[test]
fn remove_account_keeps_mail_route_when_accounts_remain() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    for (id, email) in [("acc-1", "one@example.com"), ("acc-2", "two@example.com")] {
        let account = remote_account(id, email);
        controller.store().upsert_account(&account).unwrap();
        controller.store().ensure_default_folders(&account.id).unwrap();
        controller
            .worker
            .secret_store()
            .set(&account.id, &AccountCredentials::Password("secret".into()))
            .unwrap();
    }
    let mut state = controller.hydrate().expect("hydrate");
    let removed = AccountId::from("acc-1");
    state.queue_effect(UiEffect::RemoveAccount(removed.clone()));
    controller.drain_effects(&mut state).expect("drain");
    assert_eq!(state.accounts.len(), 1);
    assert_eq!(state.active_route, Route::Mail);
    assert!(controller.worker.secret_store().get(&removed).unwrap().is_none());
    assert!(controller
        .worker
        .secret_store()
        .get(&AccountId::from("acc-2"))
        .unwrap()
        .is_some());
}

#[test]
fn login_succeeded_on_connect_marks_connected_and_keeps_route() {
    let (mut controller, mut state) = connect_state(false);
    state.cancel_onboarding();
    assert_eq!(state.active_route, Route::Onboarding);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);

    let account = remote_account("acc-lin-zhixia-fastmail-com", "lin.zhixia@fastmail.com");
    controller
        .apply_sync_event(&mut state, SyncEvent::LoginSucceeded { account })
        .expect("apply login succeeded");
    assert_eq!(controller.store().list_accounts().unwrap().len(), 1);
    assert_eq!(controller.store().list_folders().unwrap().len(), 6);
    assert_eq!(state.active_route, Route::Onboarding);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert!(state.onboarding.connected);
    assert!(!state.onboarding.can_cancel);
    assert_eq!(state.onboarding.email.text, "lin.zhixia@fastmail.com");
    assert!(state.onboarding.password.text.is_empty());
    assert!(state.onboarding.oauth_client_secret.text.is_empty());
    assert_eq!(state.accounts.len(), 1);
    assert!(matches!(state.sync_state, SyncState::Syncing { .. }));
    assert_eq!(
        state.selected_folder.as_ref().map(|id| id.as_str()),
        Some("acc-lin-zhixia-fastmail-com-inbox")
    );

    state.cancel_onboarding();
    assert_eq!(state.active_route, Route::Onboarding);
    assert!(state.onboarding.connected);
}

#[test]
fn connect_login_from_settings_revokes_cancel_permission() {
    let (mut controller, mut state) = connect_state(true);
    assert!(state.onboarding.can_cancel);
    let account = remote_account("acc-lin-zhixia-fastmail-com", "lin.zhixia@fastmail.com");
    controller
        .apply_sync_event(&mut state, SyncEvent::LoginSucceeded { account })
        .expect("apply login succeeded");
    assert!(state.onboarding.connected);
    assert!(!state.onboarding.can_cancel);
    state.cancel_onboarding();
    assert_eq!(state.active_route, Route::Onboarding);
    assert!(state.onboarding.connected);
}

#[test]
fn sync_completion_refresh_preserves_pending_appearance_and_reopens() {
    let dir = temp_dir("sync-race");
    let db = dir.join("hato.db");
    let mut controller = HatoController::open(&db).expect("open file store");
    let account_id = add_account(&controller, "acc-race");
    let mut state = controller.hydrate().expect("hydrate");
    assert_eq!(state.active_route, Route::Mail);

    state.set_theme(ThemeMode::WashiLight);
    state.settings.density = Density::Compact;
    state.queue_effect(UiEffect::SaveSettings);
    assert_eq!(controller.store().load_settings().unwrap().theme, ThemeMode::CleanLight);

    let inbox = FolderId::from("acc-race-inbox");
    let batch = DeltaBatch::new(
        vec![message(&account_id, &inbox, "m-race", "后台同步")],
        vec![],
        SyncCursor::new(1, 9, 9),
    );
    controller.worker.queue_event(SyncEvent::SyncCompleted {
        account_id: account_id.clone(),
        folder_name: "INBOX".into(),
        folder_id: inbox.clone(),
        folders: vec![],
        batch,
    });
    assert!(controller.poll_background(&mut state).expect("poll background"));
    assert_eq!(state.settings.theme, ThemeMode::WashiLight);
    assert_eq!(state.settings.density, Density::Compact);
    controller.drain_effects(&mut state).expect("drain effects");
    assert_eq!(state.settings.theme, ThemeMode::WashiLight);
    assert_eq!(state.settings.density, Density::Compact);
    assert!(state.messages.iter().any(|m| m.id == MessageId::from("m-race")));
    drop(controller);

    let reopened = HatoController::open(&db).expect("reopen file store");
    let rehydrated = reopened.hydrate().expect("rehydrate");
    assert_eq!(rehydrated.settings.theme, ThemeMode::WashiLight);
    assert_eq!(rehydrated.settings.density, Density::Compact);
    assert!(rehydrated.messages.iter().any(|m| m.id == MessageId::from("m-race")));
    drop(reopened);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn refreshing_virtual_or_local_folder_does_not_start_inbox_sync() {
    let mut controller = HatoController::open_in_memory().unwrap();
    let account = remote_account("acc-1", "lin@example.com");
    controller.store().upsert_account(&account).unwrap();
    controller.store().ensure_default_folders(&account.id).unwrap();
    let mut state = controller.hydrate().unwrap();
    state.selected_folder = Some(FolderId::from("acc-1-starred"));
    controller.apply_effect(&mut state, &UiEffect::RefreshInbox).unwrap();
    assert_eq!(state.sync_state, SyncState::Idle);

    let local = hato_domain::Folder {
        id: FolderId::from("local-notes"), account_id: None,
        name: "Notes".into(), kind: hato_domain::FolderKind::Custom, unread_count: 0,
    };
    controller.store().upsert_folder(&local).unwrap();
    controller.refresh(&mut state).unwrap();
    state.selected_folder = Some(local.id);
    controller.apply_effect(&mut state, &UiEffect::RefreshInbox).unwrap();
    assert_eq!(state.sync_state, SyncState::Idle);
}

#[test]
fn selected_trash_and_junk_resolve_only_their_account_and_exact_remote_mailbox() {
    use hato_domain::{Folder, FolderKind};
    use hato_proto::ImapMailbox;
    let controller = HatoController::open_in_memory().unwrap();
    for id in ["acc-1", "acc-2"] {
        let account = remote_account(id, &format!("{id}@example.com"));
        controller.store().upsert_account(&account).unwrap();
        controller.store().ensure_default_folders(&account.id).unwrap();
    }
    let legacy_junk_id = FolderId::from("older-junk-id");
    controller.store().upsert_folder(&Folder {
        id: legacy_junk_id.clone(), account_id: Some(AccountId::from("acc-2")),
        name: "垃圾邮件".into(), kind: FolderKind::Custom, unread_count: 0,
    }).unwrap();
    let mut state = controller.hydrate().unwrap();
    state.selected_folder = Some(FolderId::from("acc-2-trash"));
    let targets = controller.refresh_targets(&state).unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].0.id.as_str(), "acc-2");
    assert_eq!(targets[0].1.kind, FolderKind::Trash);

    let mailboxes = vec![
        ImapMailbox { name: "INBOX".into(), flags: vec![] },
        ImapMailbox { name: "垃圾邮件".into(), flags: vec!["\\Junk".into()] },
        ImapMailbox { name: "废纸篓".into(), flags: vec!["\\Trash".into()] },
        ImapMailbox { name: "项目/客户 A".into(), flags: vec![] },
        ImapMailbox { name: "Parent".into(), flags: vec!["\\Noselect".into()] },
    ];
    let catalog = sync_worker::remote_folder_catalog(
        &targets[0].0.id, &mailboxes, &state.folders,
    );
    let trash = catalog.iter().find(|(_, folder)| folder.id == targets[0].1.id).unwrap();
    assert_eq!(trash.0, "废纸篓");
    for (_, folder) in &catalog {
        controller.store().upsert_folder(folder).unwrap();
    }
    assert!(!catalog.iter().any(|(name, _)| name == "Parent"));
    for (name, kind) in [("垃圾邮件", FolderKind::Junk), ("项目/客户 A", FolderKind::Custom)] {
        let (_, folder) = catalog.iter().find(|(wire_name, _)| wire_name == name).unwrap();
        assert_eq!(folder.kind, kind);
        if kind == FolderKind::Junk {
            assert_eq!(folder.id, legacy_junk_id);
        }
        state.selected_folder = Some(folder.id.clone());
        let targets = controller.refresh_targets(&state).unwrap();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].0.id.as_str(), "acc-2");
        assert_eq!(targets[0].1.name, name);
    }
    let missing_trash = sync_worker::remote_folder_catalog(
        &AccountId::from("acc-2"), &mailboxes[..2], &state.folders,
    );
    assert!(!missing_trash.iter().any(|(_, folder)| folder.id.as_str() == "acc-2-trash"));
}

#[test]
fn inbox_refresh_keeps_all_remote_accounts_and_account_cursors_are_exact() {
    let controller = HatoController::open_in_memory().unwrap();
    for id in ["acc-1", "acc-2"] {
        let account = remote_account(id, &format!("{id}@example.com"));
        controller.store().upsert_account(&account).unwrap();
        controller.store().ensure_default_folders(&account.id).unwrap();
    }
    add_account(&controller, "local");
    let mut state = controller.hydrate().unwrap();
    for selection in [Some(FolderId::from("acc-1-inbox")), None] {
        state.selected_folder = selection;
        let targets = controller.refresh_targets(&state).unwrap();
        assert_eq!(targets.iter().map(|(account, _)| account.id.as_str()).collect::<Vec<_>>(),
            vec!["acc-1", "acc-2"]);
        assert!(targets.iter().all(|(_, folder)| folder.kind == hato_domain::FolderKind::Inbox));
    }
    let first = AccountId::from("acc-1");
    let second = AccountId::from("acc-2");
    controller.store().save_sync_cursor(&first, "INBOX", 1, 900, 2).unwrap();
    controller.store().save_sync_cursor(&first, "废纸篓", 3, 7, 4).unwrap();
    controller.store().save_sync_cursor(&second, "废纸篓", 5, 80, 6).unwrap();
    let cursors = controller.store().list_sync_cursors(&first).unwrap().into_iter()
        .map(|(name, (v, u, m))| (name, SyncCursor::new(v, u, m))).collect::<Vec<_>>();
    assert_eq!(sync_worker::mailbox_cursor(&cursors, "废纸篓"), SyncCursor::new(3, 7, 4));
    assert_eq!(sync_worker::mailbox_cursor(&cursors, "INBOX"), SyncCursor::new(1, 900, 2));
    assert_eq!(sync_worker::mailbox_cursor(&cursors, "inbox"), SyncCursor::initial());
    assert_eq!(sync_worker::mailbox_cursor(&cursors, "Trash"), SyncCursor::initial());
}

#[test]
fn empty_non_inbox_completion_persists_catalog_and_filters_its_explicit_local_folder() {
    use hato_domain::{
        ConditionField, ConditionOp, FilterAction, FilterCondition, FilterRule,
        Folder, FolderKind, MatchMode, RuleId,
    };
    let mut controller = HatoController::open_in_memory().unwrap();
    let account_id = add_account(&controller, "acc-1");
    let inbox = FolderId::from("acc-1-inbox");
    let trash = FolderId::from("acc-1-trash");
    controller.store().upsert_message(&message(&account_id, &inbox, "inbox-invoice", "invoice")).unwrap();
    controller.store().upsert_message(&message(&account_id, &trash, "trash-invoice", "invoice")).unwrap();
    controller.store().upsert_rule(&FilterRule {
        id: RuleId::from("star-invoices"), name: "Invoices".into(), enabled: true,
        account_scope: None, match_mode: MatchMode::All,
        conditions: vec![FilterCondition { field: ConditionField::Subject,
            op: ConditionOp::Contains, value: "invoice".into() }],
        actions: vec![FilterAction::Star], apply_on_receive: true, apply_on_sent: false,
        hit_count: 0,
    }).unwrap();
    let mut state = controller.hydrate().unwrap();
    state.selected_folder = Some(trash.clone());
    let remote_trash = Folder { id: trash.clone(), account_id: Some(account_id.clone()),
        name: "废纸篓".into(), kind: FolderKind::Trash, unread_count: 0 };
    let junk = Folder { id: FolderId::from("remote-junk"), account_id: Some(account_id.clone()),
        name: "垃圾邮件".into(), kind: FolderKind::Junk, unread_count: 0 };
    controller.apply_sync_event(&mut state, SyncEvent::SyncCompleted {
        account_id: account_id.clone(), folder_name: "废纸篓".into(),
        folder_id: trash.clone(), folders: vec![remote_trash, junk.clone()],
        batch: DeltaBatch::new(vec![], vec![], SyncCursor::new(8, 2, 0)),
    }).unwrap();
    assert!(controller.store().get_message(&MessageId::from("trash-invoice"))
        .unwrap().unwrap().summary.is_starred);
    assert!(!controller.store().get_message(&MessageId::from("inbox-invoice"))
        .unwrap().unwrap().summary.is_starred);
    assert_eq!(controller.store().load_sync_cursor(&account_id, "废纸篓").unwrap(), Some((8, 2, 0)));
    assert_eq!(controller.store().load_sync_cursor(&account_id, "INBOX").unwrap(), None);
    assert_eq!(state.selected_folder, Some(trash));
    assert!(state.folders.iter().any(|folder| folder.id == junk.id && folder.name == "垃圾邮件"));
    assert_eq!(state.sync_state, SyncState::Idle);
}

#[test]
fn slug_account_id_and_delete_credentials_work() {
    assert_eq!(
        sync_auth::slug_account_id("Lin.Zhixia+tag@FastMail.com").as_str(),
        "acc-lin-zhixia-tag-fastmail-com"
    );
    let controller = HatoController::open_in_memory().expect("open store");
    let account = remote_account("acc-1", "lin@example.com");
    controller
        .worker
        .secret_store()
        .set(&account.id, &AccountCredentials::Password("p".into()))
        .unwrap();
    controller.worker.delete_credentials(&account.id).unwrap();
    assert!(controller.worker.secret_store().get(&account.id).unwrap().is_none());
}
