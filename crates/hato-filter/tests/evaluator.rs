mod common;

use common::{cond, email, folder, message, rule, tag};
use hato_domain::{
    AccountId, ConditionField, ConditionOp, FilterAction, FilterRule, MatchMode, RuleId, TagId,
};
use hato_filter::evaluate_rules;

#[test]
fn evaluate_respects_enabled_account_scope_and_match_mode() {
    let msg = message(
        "m-1",
        "acc-work",
        email(Some("GitHub"), "notifications@github.com"),
        "Review requested",
        "Please review the pull request",
    );
    let mut disabled = rule(
        "r-disabled",
        vec![cond(ConditionField::From, ConditionOp::Contains, "github")],
        vec![FilterAction::Star],
    );
    disabled.enabled = false;

    let wrong_account = FilterRule {
        account_scope: Some(AccountId::from("acc-personal")),
        ..rule(
            "r-wrong-scope",
            vec![cond(ConditionField::From, ConditionOp::Contains, "github")],
            vec![FilterAction::MarkRead],
        )
    };
    let in_scope = FilterRule {
        account_scope: Some(AccountId::from("acc-work")),
        ..rule(
            "r-in-scope",
            vec![cond(ConditionField::From, ConditionOp::Contains, "github")],
            vec![FilterAction::AddTag(TagId::from("tag-oss"))],
        )
    };
    let outcome = evaluate_rules(&[disabled, wrong_account, in_scope], &msg);
    assert_eq!(outcome.matched_rules, vec![RuleId::from("r-in-scope")]);
    assert_eq!(outcome.added_tags, vec![tag("tag-oss")]);

    let all_miss = rule(
        "r-all",
        vec![
            cond(ConditionField::From, ConditionOp::Contains, "github"),
            cond(ConditionField::Subject, ConditionOp::Equals, "does not match"),
        ],
        vec![FilterAction::Star],
    );
    let any_hit = FilterRule {
        match_mode: MatchMode::Any,
        ..all_miss.clone()
    };
    assert!(!evaluate_rules(std::slice::from_ref(&all_miss), &msg).is_match());
    let any_outcome = evaluate_rules(&[any_hit], &msg);
    assert!(any_outcome.is_match());
    assert!(any_outcome.starred);
}

#[test]
fn evaluate_accumulates_actions_and_honors_stop_processing() {
    let msg = message(
        "m-2",
        "acc-work",
        email(None, "wg@rust-mail.dev"),
        "[rust-mail-wg] Agenda",
        "Agenda for December",
    );
    let first = FilterRule {
        match_mode: MatchMode::Any,
        ..rule(
            "r-first",
            vec![cond(ConditionField::From, ConditionOp::Contains, "rust-mail")],
            vec![
                FilterAction::AddTag(tag("tag-oss")),
                FilterAction::AddTag(tag("tag-oss")),
                FilterAction::AddTag(tag("tag-work")),
                FilterAction::MoveToFolder(folder("archive")),
                FilterAction::MarkRead,
            ],
        )
    };
    let second = rule(
        "r-second",
        vec![cond(ConditionField::Subject, ConditionOp::StartsWith, "[rust-mail-wg]")],
        vec![FilterAction::Star, FilterAction::StopProcessing],
    );
    let third = rule(
        "r-third",
        vec![cond(ConditionField::Body, ConditionOp::Contains, "agenda")],
        vec![FilterAction::MoveToFolder(folder("trash"))],
    );
    let outcome = evaluate_rules(&[first.clone(), second, third.clone()], &msg);
    assert_eq!(
        outcome.matched_rules,
        vec![RuleId::from("r-first"), RuleId::from("r-second")]
    );
    assert_eq!(outcome.added_tags, vec![tag("tag-oss"), tag("tag-work")]);
    assert_eq!(outcome.moved_to, Some(folder("archive")));
    assert!(outcome.marked_read && outcome.starred);

    // Without StopProcessing the third rule overwrites the move target.
    let second_no_stop = rule(
        "r-second",
        vec![cond(ConditionField::Subject, ConditionOp::StartsWith, "[rust-mail-wg]")],
        vec![FilterAction::Star],
    );
    let outcome = evaluate_rules(&[first, second_no_stop, third], &msg);
    assert_eq!(outcome.matched_rules.len(), 3);
    assert_eq!(outcome.moved_to, Some(folder("trash")));
}

#[test]
fn stop_processing_only_stops_subsequent_rules() {
    let msg = message("m-3", "acc-1", email(None, "a@example.org"), "Hello", "Body");
    let stopper = rule(
        "r-stop",
        vec![cond(ConditionField::Subject, ConditionOp::Contains, "hello")],
        vec![
            FilterAction::StopProcessing,
            FilterAction::Star,
            FilterAction::AddTag(tag("tag-important")),
        ],
    );
    let later = rule(
        "r-later",
        vec![cond(ConditionField::Subject, ConditionOp::Contains, "hello")],
        vec![FilterAction::MarkRead],
    );
    let outcome = evaluate_rules(&[stopper, later], &msg);
    assert_eq!(outcome.matched_rules, vec![RuleId::from("r-stop")]);
    assert!(outcome.starred);
    assert_eq!(outcome.added_tags, vec![tag("tag-important")]);
    assert!(!outcome.marked_read);
}

#[test]
fn last_matching_rule_wins_folder_move() {
    let msg = message("m-4", "acc-1", email(None, "a@example.org"), "Hello", "Body");
    let first = rule(
        "r-one",
        vec![cond(ConditionField::Subject, ConditionOp::Equals, "hello")],
        vec![FilterAction::MoveToFolder(folder("archive"))],
    );
    let second = rule(
        "r-two",
        vec![cond(ConditionField::Body, ConditionOp::Contains, "body")],
        vec![FilterAction::MoveToFolder(folder("trash"))],
    );
    let outcome = evaluate_rules(&[first, second], &msg);
    assert_eq!(outcome.moved_to, Some(folder("trash")));
}
