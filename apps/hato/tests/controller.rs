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

use common::{add_account, draft, message, temp_dir};
use controller::HatoController;
use hato_domain::{
    ConditionField, ConditionOp, EmailAddress, FilterAction, FilterCondition, FilterRule, FilterTab,
    FolderId, MatchMode, MessageId, RuleId, SyncState, Tag, TagId,
};
use hato_ui::{Route, UiEffect};

#[test]
fn empty_memory_boot_hydrates_onboarding_without_seeding() {
    let controller = HatoController::open_in_memory().expect("open store");
    let state = controller.hydrate().expect("hydrate");
    assert!(state.accounts.is_empty());
    assert!(state.folders.is_empty());
    assert!(state.tags.is_empty());
    assert!(state.rules.is_empty());
    assert!(state.messages.is_empty());
    assert_eq!(state.active_route, Route::Onboarding);
    assert!(!state.onboarding.can_cancel);
    assert_eq!(state.sync_state, SyncState::Idle);
    assert!(state.selected_folder.is_none());
    assert!(state.selected_message.is_none());
    assert!(controller.store().list_accounts().unwrap().is_empty());
    assert!(controller.store().list_messages(None, None, FilterTab::All, "").unwrap().is_empty());
}

#[test]
fn empty_file_boot_is_clean_and_creates_vault_beside_database() {
    let dir = temp_dir("file-boot");
    let db = dir.join("hato.db");
    let controller = HatoController::open(&db).expect("open file store");
    let state = controller.hydrate().expect("hydrate");
    assert!(state.accounts.is_empty());
    assert_eq!(state.active_route, Route::Onboarding);
    assert!(dir.join("hato.db.secrets").join("hato.vault").exists());
    drop(controller);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn toggle_read_star_archive_and_delete_apply_to_store() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    let account_id = add_account(&controller, "acc-1");
    let inbox = FolderId::from("acc-1-inbox");
    controller.store().upsert_message(&message(&account_id, &inbox, "m-1", "First")).unwrap();
    controller.store().upsert_message(&message(&account_id, &inbox, "m-2", "Second")).unwrap();
    let mut state = controller.hydrate().expect("hydrate state");
    assert_eq!(state.active_route, Route::Mail);
    let selected = state.selected_message.as_ref().expect("selected").summary.clone();

    state.queue_effect(UiEffect::ToggleRead(selected.id.clone()));
    controller.drain_effects(&mut state).expect("drain");
    assert!(controller.store().get_message(&selected.id).unwrap().unwrap().summary.is_read);

    state.queue_effect(UiEffect::ToggleStar(selected.id.clone()));
    controller.drain_effects(&mut state).expect("drain");
    assert!(controller.store().get_message(&selected.id).unwrap().unwrap().summary.is_starred);

    state.queue_effect(UiEffect::ArchiveMessage(selected.id.clone()));
    controller.drain_effects(&mut state).expect("drain");
    let archived = controller.store().get_message(&selected.id).unwrap().unwrap();
    assert_eq!(archived.summary.folder_id, FolderId::from("acc-1-archive"));
    assert!(state.selected_message.is_none());

    let victim = state.messages.iter().find(|m| m.id != selected.id).unwrap().id.clone();
    state.queue_effect(UiEffect::DeleteMessage(victim.clone()));
    controller.drain_effects(&mut state).expect("drain");
    assert!(controller.store().get_message(&victim).unwrap().is_none());
}

#[test]
fn select_message_effect_loads_detail() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    let account_id = add_account(&controller, "acc-1");
    let inbox = FolderId::from("acc-1-inbox");
    controller.store().upsert_message(&message(&account_id, &inbox, "m-1", "First")).unwrap();
    controller.store().upsert_message(&message(&account_id, &inbox, "m-2", "Second")).unwrap();
    let mut state = controller.hydrate().expect("hydrate state");
    let target = state.messages.iter().find(|m| m.id == MessageId::from("m-2")).unwrap().id.clone();
    state.clear_selected_message();
    state.queue_effect(UiEffect::SelectMessage(target.clone()));
    controller.drain_effects(&mut state).expect("drain");
    assert_eq!(state.selected_message.unwrap().summary.id, target);
}

#[test]
fn save_and_delete_rule_effects_persist() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    let mut state = controller.hydrate().expect("hydrate state");
    let rule = FilterRule {
        id: RuleId::from("rule-test"),
        name: "Test rule".to_owned(),
        enabled: true,
        account_scope: None,
        match_mode: MatchMode::All,
        conditions: vec![FilterCondition {
            field: ConditionField::Subject,
            op: ConditionOp::Contains,
            value: "invoice".to_owned(),
        }],
        actions: vec![FilterAction::Star, FilterAction::StopProcessing],
        apply_on_receive: true,
        apply_on_sent: false,
        hit_count: 0,
    };
    state.queue_effect(UiEffect::SaveRule(rule.clone()));
    controller.drain_effects(&mut state).expect("drain");
    assert!(controller.store().list_rules().unwrap().iter().any(|r| r.id == rule.id));
    assert_eq!(state.selected_rule_id, Some(rule.id.clone()));
    state.queue_effect(UiEffect::DeleteRule(rule.id.clone()));
    controller.drain_effects(&mut state).expect("drain");
    assert!(!controller.store().list_rules().unwrap().iter().any(|r| r.id == rule.id));
}

#[test]
fn run_rules_now_applies_enabled_rules_and_bumps_hits() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    let account_id = add_account(&controller, "acc-1");
    controller.store().upsert_tag(&Tag::new("tag-oss", "OSS", "#336699").unwrap()).unwrap();
    let inbox = FolderId::from("acc-1-inbox");
    controller.store().upsert_message(&message(&account_id, &inbox, "m-1", "Build passed")).unwrap();
    let rule = FilterRule {
        id: RuleId::from("rule-test-run"),
        name: "Tag GitHub".to_owned(),
        enabled: true,
        account_scope: None,
        match_mode: MatchMode::All,
        conditions: vec![FilterCondition {
            field: ConditionField::From,
            op: ConditionOp::Contains,
            value: "notifications@github.com".to_owned(),
        }],
        actions: vec![FilterAction::AddTag(TagId::from("tag-oss"))],
        apply_on_receive: false,
        apply_on_sent: false,
        hit_count: 0,
    };
    controller.store().upsert_rule(&rule).unwrap();
    let mut state = controller.hydrate().expect("hydrate state");
    state.queue_effect(UiEffect::RunRulesNow);
    controller.drain_effects(&mut state).expect("drain");
    let updated = controller.store().get_message(&MessageId::from("m-1")).unwrap().unwrap();
    assert!(updated.summary.tags.contains(&TagId::from("tag-oss")));
    let hits = controller.store().list_rules().unwrap().into_iter()
        .find(|r| r.id == rule.id).unwrap().hit_count;
    assert!(hits >= 1);
    assert!(state.status_notice.is_some());
}

#[test]
fn save_settings_and_draft_round_trip() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    let account_id = add_account(&controller, "acc-1");
    let mut state = controller.hydrate().expect("hydrate state");
    let theme = state.toggle_theme();
    state.queue_effect(UiEffect::SaveSettings);
    controller.drain_effects(&mut state).expect("drain");
    assert_eq!(controller.store().load_settings().unwrap().theme, theme);
    let draft = draft(&account_id, "draft-test", vec![EmailAddress::new(Some("Bob"), "bob@example.com")], "Hello");
    state.queue_effect(UiEffect::SaveDraft(draft.clone()));
    controller.drain_effects(&mut state).expect("drain");
    assert!(controller.store().list_drafts().unwrap().iter().any(|d| d.id == draft.id));
}

#[test]
fn send_draft_rejects_invalid_and_records_local_sent_copy() {
    let mut controller = HatoController::open_in_memory().expect("open store");
    let account_id = add_account(&controller, "acc-1");
    let mut state = controller.hydrate().expect("hydrate state");
    let invalid = draft(&account_id, "draft-invalid", Vec::new(), "Body");
    state.queue_effect(UiEffect::SendDraft(invalid));
    controller.drain_effects(&mut state).expect("drain");
    assert!(state.status_notice.as_deref().is_some_and(|n| n.contains("recipient")));

    let valid = draft(
        &account_id,
        "draft-valid",
        vec![EmailAddress::new(Some("Bob"), "bob@example.com")],
        "正文内容",
    );
    state.queue_effect(UiEffect::SendDraft(valid));
    controller.drain_effects(&mut state).expect("drain");
    let sent = controller.store()
        .list_messages(Some(&FolderId::from("acc-1-sent")), None, FilterTab::All, "").unwrap();
    assert!(sent.iter().any(|m| m.id == MessageId::from("sent-draft-valid")));
}

#[test]
fn import_eml_imports_messages_runs_rules_and_refreshes_inbox() {
    let dir = temp_dir("import");
    let from = "GitHub <notifications@github.com>";
    let to = "lin.zhixia@fastmail.com";
    let subject = "Build passed";
    std::fs::write(
        dir.join("a.eml"),
        format!("From: {from}\r\nTo: {to}\r\nSubject: {subject}\r\nDate: Tue, 24 Dec 2026 09:00:00 +0000\r\nMessage-ID: <m1@example.com>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nBody of {subject}.\r\n"),
    ).expect("write eml");
    let mut controller = HatoController::open_in_memory().expect("open store");
    controller.store().upsert_tag(&Tag::new("tag-oss", "OSS", "#336699").unwrap()).unwrap();
    let rule = FilterRule {
        id: RuleId::from("rule-github"),
        name: "GitHub".to_owned(),
        enabled: true,
        account_scope: None,
        match_mode: MatchMode::All,
        conditions: vec![FilterCondition {
            field: ConditionField::From,
            op: ConditionOp::Contains,
            value: "notifications@github.com".to_owned(),
        }],
        actions: vec![FilterAction::AddTag(TagId::from("tag-oss"))],
        apply_on_receive: true,
        apply_on_sent: false,
        hit_count: 0,
    };
    controller.store().upsert_rule(&rule).unwrap();
    let outcome = controller.import_eml(&dir).expect("import");
    assert_eq!(outcome.imported, 1);
    assert!(outcome.report.scanned >= 1);
    assert!(outcome.report.rule_hits >= 1);
    let imported = controller.store().get_message(&MessageId::from("local:a")).unwrap().unwrap();
    assert!(imported.summary.tags.contains(&TagId::from("tag-oss")));

    std::fs::write(
        dir.join("b.eml"),
        format!("From: Carol <carol@example.com>\r\nTo: {to}\r\nSubject: Second message\r\nDate: Tue, 24 Dec 2026 10:00:00 +0000\r\nMessage-ID: <m2@example.com>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nBody.\r\n"),
    ).expect("write second eml");
    let mut state = controller.hydrate().expect("hydrate");
    state.queue_effect(UiEffect::RefreshInbox);
    controller.drain_effects(&mut state).expect("refresh");
    assert!(controller.store().get_message(&MessageId::from("local:b")).unwrap().is_some());
    std::fs::remove_dir_all(&dir).ok();
}
