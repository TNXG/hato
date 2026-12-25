mod common;

use common::{cond, email, message, rule, seeded_store, tag, work_folder};
use hato_domain::{ConditionField, ConditionOp, FilterAction, FolderId, MessageId, RuleId};
use hato_filter::{
    apply_rules_to_message, run_rules_on_folder, BatchApplyReport, FilterError,
};
use hato_store::{MailStore, StoreError};

#[test]
fn apply_updates_flags_tags_folder_and_hit_count() {
    let store = seeded_store();
    let rules = store.list_rules().expect("list seed rules");
    let msg = store
        .get_message(&MessageId::from("m-fastmail-invoice"))
        .expect("get message")
        .expect("seed message exists");
    let outcome = apply_rules_to_message(&store, &rules, &msg).expect("apply rules");
    assert_eq!(outcome.matched_rules, vec![RuleId::from("rule-fastmail-billing")]);
    assert_eq!(outcome.added_tags, vec![tag("tag-billing")]);
    assert_eq!(outcome.moved_to, Some(work_folder("archive")));

    let updated = store
        .get_message(&msg.summary.id)
        .expect("reload message")
        .expect("message exists");
    assert_eq!(updated.summary.folder_id, work_folder("archive"));
    assert!(updated.summary.tags.contains(&tag("tag-billing")));
    let updated_rule = store
        .list_rules()
        .expect("list rules")
        .into_iter()
        .find(|r| r.id == RuleId::from("rule-fastmail-billing"))
        .expect("rule exists");
    assert_eq!(updated_rule.hit_count, 13);
}

#[test]
fn apply_with_unpersisted_rule_skips_hit_counter_only() {
    let store = seeded_store();
    let msg = message(
        "m-adhoc",
        "acc-personal",
        email(None, "friend@example.org"),
        "Hello",
        "Body",
    );
    store.upsert_message(&msg).expect("upsert message");
    let adhoc = rule(
        "r-adhoc",
        vec![cond(ConditionField::From, ConditionOp::Contains, "friend")],
        vec![FilterAction::MarkRead, FilterAction::AddTag(tag("tag-important"))],
    );
    let outcome = apply_rules_to_message(&store, &[adhoc], &msg).expect("apply adhoc");
    assert!(outcome.marked_read);
    let updated = store.get_message(&msg.summary.id).expect("reload").expect("exists");
    assert!(updated.summary.is_read);
    assert!(updated.summary.tags.contains(&tag("tag-important")));
}

#[test]
fn apply_reports_store_errors_for_missing_targets() {
    let store = MailStore::open_in_memory().expect("open store");
    let msg = message(
        "m-missing",
        "acc-personal",
        email(None, "friend@example.org"),
        "Hello",
        "Body",
    );
    let r = rule(
        "r-missing",
        vec![cond(ConditionField::From, ConditionOp::Contains, "friend")],
        vec![FilterAction::MarkRead],
    );
    let err = apply_rules_to_message(&store, &[r], &msg).expect_err("message not stored");
    assert!(matches!(
        &err,
        FilterError::Store(StoreError::NotFound(message)) if message.contains("m-missing")
    ));
}

#[test]
fn run_on_inbox_applies_seed_rules_end_to_end() {
    let store = seeded_store();
    let report =
        run_rules_on_folder(&store, Some(&work_folder("inbox"))).expect("run on inbox");
    assert_eq!(report.scanned, 5);
    assert_eq!(report.matched_messages, 4);
    assert_eq!(report.rule_hits, 4);

    // Arch security: starred + tags (tags already present in seed).
    let arch = store
        .get_message(&MessageId::from("m-arch-security"))
        .expect("get arch")
        .expect("exists");
    assert!(arch.summary.is_starred);
    assert!(arch.summary.tags.contains(&tag("tag-security")));
    assert!(arch.summary.tags.contains(&tag("tag-important")));

    // Mailer moved to archive, non-matching message stays in inbox.
    let moved = store
        .get_message(&MessageId::from("m-rust-wg-notes"))
        .expect("get wg")
        .expect("exists");
    assert_eq!(moved.summary.folder_id, work_folder("archive"));
    let untouched = store
        .get_message(&MessageId::from("m-zhou-exhibition"))
        .expect("get zhou")
        .expect("exists");
    assert_eq!(untouched.summary.folder_id, work_folder("inbox"));
    let remaining = store
        .list_messages(
            Some(&work_folder("inbox")),
            None,
            hato_domain::FilterTab::All,
            "",
        )
        .expect("list inbox");
    // GitHub and Arch security only tag/star, so they stay in the inbox.
    assert_eq!(remaining.len(), 3);
    assert!(remaining.iter().any(|m| m.id == MessageId::from("m-zhou-exhibition")));

    let hit = |id: &str| {
        store
            .list_rules()
            .expect("list rules")
            .into_iter()
            .find(|r| r.id == RuleId::from(id))
            .expect("rule")
            .hit_count
    };
    assert_eq!(hit("rule-github-notch"), 19);
    assert_eq!(hit("rule-arch-security"), 8);
    assert_eq!(hit("rule-fastmail-billing"), 13);
    assert_eq!(hit("rule-rust-mail-wg"), 32);
}

#[test]
fn run_on_all_messages_and_unknown_folder() {
    let store = seeded_store();
    let all = run_rules_on_folder(&store, None).expect("run on all");
    // Adds rust-wg-agenda (already archived, matches List-Id rule).
    assert_eq!(all.scanned, 8);
    assert_eq!(all.matched_messages, 5);
    assert_eq!(all.rule_hits, 5);

    let unknown = run_rules_on_folder(&store, Some(&FolderId::from("does-not-exist")))
        .expect("unknown folder");
    assert_eq!(unknown, BatchApplyReport::default());
}

#[test]
fn run_stops_downstream_rules_after_stop_processing() {
    let store = seeded_store();
    for existing in store.list_rules().expect("list seed rules") {
        store.delete_rule(&existing.id).expect("delete seed rule");
    }
    for existing in store
        .list_messages(None, None, hato_domain::FilterTab::All, "")
        .expect("list seed messages")
    {
        store.delete_message(&existing.id).expect("delete seed message");
    }
    let mut msg = message(
        "m-stop",
        "acc-work",
        email(Some("Rust Mail WG"), "wg@rust-mail.dev"),
        "[rust-mail-wg] Notes",
        "Meeting notes",
    );
    msg.summary.folder_id = work_folder("inbox");
    store.upsert_message(&msg).expect("upsert message");
    let first = rule(
        "r-first",
        vec![cond(ConditionField::From, ConditionOp::Contains, "rust-mail")],
        vec![FilterAction::AddTag(tag("tag-oss")), FilterAction::StopProcessing],
    );
    let second = rule(
        "r-second",
        vec![cond(ConditionField::Body, ConditionOp::Contains, "notes")],
        vec![FilterAction::Star],
    );
    store.upsert_rule(&first).expect("upsert first");
    store.upsert_rule(&second).expect("upsert second");

    let report = run_rules_on_folder(&store, Some(&work_folder("inbox"))).expect("run");
    assert_eq!(report.scanned, 1);
    assert_eq!(report.matched_messages, 1);
    assert_eq!(report.rule_hits, 1);
    let updated = store.get_message(&msg.summary.id).expect("reload").expect("exists");
    assert!(!updated.summary.is_starred);
    assert!(updated.summary.tags.contains(&tag("tag-oss")));
    let rules = store.list_rules().expect("list rules");
    assert_eq!(rules[0].hit_count, 1);
    assert_eq!(rules[1].hit_count, 0);
}
