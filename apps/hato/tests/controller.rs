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
    assert!(!controller.store().get_message(&selected.id).unwrap().unwrap().summary.is_read);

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
fn a_failed_remote_read_write_reports_pending_local_state() {
    let mut controller = HatoController::open_in_memory().unwrap();
    let account = common::remote_account("acc-1", "qa@example.com");
    controller.store().upsert_account(&account).unwrap();
    controller.store().ensure_default_folders(&account.id).unwrap();
    let inbox = FolderId::from("acc-1-inbox");
    let visible = message(&account.id, &inbox, "m-0", "First");
    let remote = message(&account.id, &inbox, "imap:5:acc-1:5:INBOX:8:27", "Remote note");
    for detail in [&visible, &remote] {
        controller.store().upsert_message(detail).unwrap();
    }
    let mut state = controller.hydrate().unwrap();
    state.queue_effect(UiEffect::SelectMessage(remote.summary.id.clone()));
    controller.drain_effects(&mut state).unwrap();
    assert!(state.selected_message.as_ref().unwrap().summary.is_read);

    let until = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while std::time::Instant::now() < until && state.read_sync_error.is_none() {
        controller.poll_background(&mut state).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let notice = state.read_sync_error.as_deref().expect("unsynced read state must be reported");
    assert!(notice.contains("未找到账户凭据"), "{notice}");
    controller.store().upsert_message(&remote).unwrap();
    assert!(controller.store().get_message(&remote.summary.id).unwrap().unwrap().summary.is_read);
    let mut rt = rune::Runtime::new(state, hato_ui::view, (390.0, 800.0), rune::Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(rt.elements().iter().any(|element| {
        element.key.as_deref() == Some("read-sync-notice")
            && element.label.as_deref().is_some_and(|label| label.contains("未找到账户凭据"))
    }));
}

#[test]
fn read_outbox_survives_restart_and_rejects_stale_confirmation() {
    let dir = temp_dir("read-outbox");
    let db = dir.join("mail.db");
    let controller = HatoController::open(&db).unwrap();
    let account = common::remote_account("acc-1", "qa@example.com");
    controller.store().upsert_account(&account).unwrap();
    controller.store().ensure_default_folders(&account.id).unwrap();
    let inbox = FolderId::from("acc-1-inbox");
    let mut remote = message(&account.id, &inbox, "graph:m-1", "Remote");
    let local = message(&account.id, &inbox, "local:m-2", "Imported");
    for detail in [&remote, &local] {
        controller.store().upsert_message(detail).unwrap();
    }

    controller.store().set_read_group(&remote.summary.id, std::slice::from_ref(&local.summary.id), true).unwrap();
    let initial = controller.store().pending_read_changes().unwrap();
    let [first] = initial.as_slice() else { panic!("only the server message should be queued") };
    assert_eq!(first.message_id, remote.summary.id);
    assert!(first.is_read);
    drop(controller);

    let controller = HatoController::open(&db).unwrap();
    let store = controller.store();
    assert_eq!(store.pending_read_changes().unwrap(), initial);
    store.set_read_group(&remote.summary.id, &[], false).unwrap();
    store.confirm_read_changes(&[(first.sequence, true)]).unwrap();
    let next = store.pending_read_changes().unwrap();
    let [last] = next.as_slice() else { panic!("newer unread change must remain queued") };
    assert!(!last.is_read);
    assert!(last.sequence > first.sequence);
    remote.summary.is_read = true;
    store.upsert_message(&remote).unwrap();
    assert!(!store.get_message(&remote.summary.id).unwrap().unwrap().summary.is_read);

    store.confirm_read_changes(&[(last.sequence, false)]).unwrap();
    assert!(!store.has_pending_read_changes().unwrap());
    store.upsert_message(&remote).unwrap();
    assert!(store.get_message(&remote.summary.id).unwrap().unwrap().summary.is_read);
    drop(controller);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn startup_marks_only_the_initial_reader_group_read() {
    let controller = HatoController::open_in_memory().unwrap();
    let account = add_account(&controller, "acc-1");
    let inbox = FolderId::from("acc-1-inbox");
    for (id, subject) in [("m-1", "Notice"), ("m-2", "Notice"), ("m-3", "Other")] {
        controller.store().upsert_message(&message(&account, &inbox, id, subject)).unwrap();
    }

    let state = controller.hydrate().unwrap();
    let selected = &state.selected_message.as_ref().unwrap().summary;
    assert_eq!(selected.id.as_str(), "m-1");
    assert!(selected.is_read);
    assert_eq!(selected.thread_count, 2);
    assert_eq!(state.unread_count(), 1);
    assert_eq!(state.folders.iter().find(|f| f.id == inbox).unwrap().unread_count, 1);
    let unread = controller.store().list_messages(Some(&inbox), None, FilterTab::Unread, "").unwrap();
    assert_eq!(unread.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["m-3"]);
}

#[test]
fn only_consecutive_messages_with_identical_content_collapse_in_each_folder() {
    let controller = HatoController::open_in_memory().unwrap();
    let account = add_account(&controller, "acc-1");
    let other_account = add_account(&controller, "acc-2");
    let inbox = FolderId::from("acc-1-inbox");
    let archive = FolderId::from("acc-1-archive");
    let mut already_read = message(&account, &inbox, "m-00", "Read");
    already_read.summary.sent_at_epoch += 90;
    already_read.summary.is_read = true;
    let mut newest = message(&account, &inbox, "m-01", "Notice");
    newest.summary.sent_at_epoch += 60;
    newest.summary.is_read = true;
    let first_copy = message(&account, &inbox, "m-02", "Notice");
    let second_copy = message(&account, &inbox, "m-03", "Notice");
    let separator = message(&account, &inbox, "m-04", "Other");
    let separated = message(&account, &inbox, "m-05", "Notice");
    let mut different_body = message(&account, &inbox, "m-06", "Notice");
    different_body.body_text.push_str(" with a different ending");
    let mut different_html = message(&account, &inbox, "m-07", "Notice");
    different_html.body_html = Some("<p>Different HTML</p>".into());
    let mut other_folder = message(&account, &archive, "m-08", "Notice");
    other_folder.summary.sent_at_epoch += 30;
    let other_inbox = FolderId::from("acc-2-inbox");
    let another_account = message(&other_account, &other_inbox, "m-09", "Notice");
    let mut with_attachment = message(&account, &inbox, "m-10", "Notice");
    with_attachment.summary.has_attachments = true;
    with_attachment.attachments.push(hato_domain::AttachmentMeta {
        id: "a-1".into(), filename: "report.pdf".into(), mime_type: "application/pdf".into(),
        size_bytes: 100,
    });
    let mut another_attachment = with_attachment.clone();
    another_attachment.summary.id = MessageId::from("m-11");

    for detail in [
        already_read, newest, first_copy, second_copy, separator, separated, different_body, different_html,
        other_folder, another_account, with_attachment, another_attachment,
    ] {
        controller.store().upsert_message(&detail).unwrap();
    }

    let mut state = controller.hydrate().unwrap();
    let rows: Vec<_> = state.messages.iter()
        .map(|m| (m.id.as_str(), m.thread_count, m.is_read))
        .collect();
    assert_eq!(rows, [
        ("m-00", 1, true), ("m-01", 3, false), ("m-08", 1, false),
        ("m-04", 1, false), ("m-05", 1, false),
        ("m-06", 1, false), ("m-07", 1, false),
        ("m-09", 1, false), ("m-10", 1, false), ("m-11", 1, false),
    ]);
    state.set_search_query("Notice");
    assert_eq!(state.filtered_messages().iter().filter(|m| m.thread_count == 3).count(), 1);
    assert!(state.filtered_messages().iter().any(|m| m.id.as_str() == "m-05"));
    assert_eq!(controller.store().list_messages(None, None, FilterTab::All, "").unwrap().len(), 12);
    assert_eq!(state.unread_count(), 10, "count all unread originals, including hidden copies");
}

#[test]
fn explicitly_opening_a_group_marks_all_copies_read_across_reopen_and_sync() {
    let dir = temp_dir("read-group");
    let db = dir.join("mail.db");
    let mut controller = HatoController::open(&db).unwrap();
    let account = add_account(&controller, "acc-1");
    let inbox = FolderId::from("acc-1-inbox");
    let first = message(&account, &inbox, "m-1", "Notice");
    let second = message(&account, &inbox, "m-2", "Notice");
    let unrelated = message(&account, &inbox, "m-3", "Other");
    let mut initial = message(&account, &inbox, "m-0", "First preview");
    initial.summary.is_read = true;
    for detail in [&initial, &first, &second, &unrelated] {
        controller.store().upsert_message(detail).unwrap();
    }
    let mut state = controller.hydrate().unwrap();
    assert_eq!(state.selected_message.as_ref().unwrap().summary.id.as_str(), "m-0");
    state.set_filter_tab(FilterTab::Unread);
    state.queue_effect(UiEffect::SelectMessage(first.summary.id.clone()));
    controller.drain_effects(&mut state).unwrap();
    let selected = &state.selected_message.as_ref().unwrap().summary;
    assert!(selected.is_read);
    assert_eq!(selected.thread_count, 2);
    assert_eq!(state.unread_count(), 1);
    assert_eq!(state.filtered_messages().iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["m-3"]);

    drop(controller);
    let mut controller = HatoController::open(&db).unwrap();
    controller.store().upsert_message(&second).unwrap();
    for id in [&first.summary.id, &second.summary.id] {
        assert!(controller.store().get_message(id).unwrap().unwrap().summary.is_read);
    }

    let mut state = controller.hydrate().unwrap();
    state.set_filter_tab(FilterTab::Unread);
    state.queue_effect(UiEffect::SelectMessage(first.summary.id.clone()));
    state.queue_effect(UiEffect::ToggleRead(first.summary.id.clone()));
    controller.drain_effects(&mut state).unwrap();
    let mut remote_read = second.clone();
    remote_read.summary.is_read = true;
    controller.store().upsert_message(&remote_read).unwrap();
    controller.refresh(&mut state).unwrap();
    for id in [&first.summary.id, &second.summary.id] {
        assert!(!controller.store().get_message(id).unwrap().unwrap().summary.is_read);
    }
    assert!(!state.selected_message.as_ref().unwrap().summary.is_read);
    assert_eq!(state.filtered_messages().iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["m-1", "m-3"]);
    drop(controller);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reader_read_control_toggles_the_store_at_desktop_and_mobile_widths() {
    let mut controller = HatoController::open_in_memory().unwrap();
    let account = add_account(&controller, "acc-1");
    let inbox = FolderId::from("acc-1-inbox");
    let detail = message(&account, &inbox, "m-1", "Notice");
    controller.store().upsert_message(&detail).unwrap();

    let mut state = controller.hydrate().unwrap();
    for (width, key, label, read) in [
        (390.0, "mobile-reader-toggle-read", "标记为未读", false),
        (1280.0, "reader-toggle-read", "标记为已读", true),
        (740.0, "reader-toggle-read", "标记为未读", false),
    ] {
        let mut rt = rune::Runtime::new(state, hato_ui::view, (width, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let control = rt.elements().into_iter().find(|el| el.key.as_deref() == Some(key));
        assert_eq!(control.as_ref().and_then(|el| el.label.as_deref()), Some(label));
        let [x, _, w, _] = control.unwrap().rect;
        assert!(x + w <= width, "the read control must fit the viewport");
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        controller.drain_effects(&mut rt.state).unwrap();
        assert_eq!(rt.state.selected_message.as_ref().unwrap().summary.is_read, read);
        state = rt.state;
    }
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
