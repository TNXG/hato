#![forbid(unsafe_code)]

use hato_domain::*;

fn cond(field: ConditionField, op: ConditionOp, value: &str) -> FilterCondition {
    FilterCondition {
        field,
        op,
        value: value.to_owned(),
    }
}

fn sample_rule() -> FilterRule {
    FilterRule {
        id: RuleId::from("r-1"),
        name: "Newsletters".to_owned(),
        enabled: true,
        account_scope: None,
        match_mode: MatchMode::All,
        conditions: vec![cond(ConditionField::From, ConditionOp::Contains, "news@")],
        actions: vec![FilterAction::AddTag(TagId::from("t-1")), FilterAction::MarkRead],
        apply_on_receive: true,
        apply_on_sent: false,
        hit_count: 0,
    }
}

#[test]
fn condition_validation_rules() {
    assert!(cond(ConditionField::HasAttachment, ConditionOp::IsTrue, "").validate().is_ok());
    assert_eq!(
        cond(ConditionField::From, ConditionOp::IsTrue, "").validate(),
        Err(DomainError::InvalidFilterCondition(
            "is_true requires has_attachment, got from".to_owned()
        ))
    );
    for op in [
        ConditionOp::Contains,
        ConditionOp::Equals,
        ConditionOp::StartsWith,
        ConditionOp::EndsWith,
    ] {
        assert!(matches!(
            cond(ConditionField::Subject, op, "   ").validate(),
            Err(DomainError::InvalidFilterCondition(_))
        ));
        assert!(cond(ConditionField::Subject, op, "hello").validate().is_ok());
    }
    assert_eq!(ConditionField::HeaderListId.as_str(), "header_list_id");
    assert_eq!(ConditionOp::StartsWith.as_str(), "starts_with");
    assert_eq!(MatchMode::default(), MatchMode::All);
}

#[test]
fn condition_matching_is_case_insensitive() {
    let subject = "  Weekly Newsletter  ";
    for (op, value, expected) in [
        (ConditionOp::Contains, "news", true),
        (ConditionOp::Contains, "invoice", false),
        (ConditionOp::Equals, "weekly newsletter", true),
        (ConditionOp::StartsWith, "WEEKLY", true),
        (ConditionOp::StartsWith, "news", false),
        (ConditionOp::EndsWith, "letter", true),
    ] {
        assert_eq!(
            cond(ConditionField::Subject, op, value).matches(subject),
            expected,
            "{value}"
        );
    }
    let attachment = cond(ConditionField::HasAttachment, ConditionOp::IsTrue, "");
    for truthy in ["true", "TRUE", " 1 ", "yes", "On"] {
        assert!(attachment.matches(truthy), "{truthy}");
    }
    for falsy in ["false", "0", "no", "off", ""] {
        assert!(!attachment.matches(falsy), "{falsy}");
    }
}

#[test]
fn action_validation_and_stop_detection() {
    assert!(FilterAction::MarkRead.validate().is_ok());
    assert!(FilterAction::Star.validate().is_ok());
    assert!(FilterAction::StopProcessing.validate().is_ok());
    assert!(FilterAction::StopProcessing.stops_processing());
    assert!(!FilterAction::Star.stops_processing());
    assert!(FilterAction::AddTag(TagId::from("t")).validate().is_ok());
    assert!(FilterAction::MoveToFolder(FolderId::from("inbox")).validate().is_ok());
    assert!(matches!(
        FilterAction::AddTag(TagId::from(" ")).validate(),
        Err(DomainError::InvalidFilterRule(_))
    ));
    assert!(matches!(
        FilterAction::MoveToFolder(FolderId::from("")).validate(),
        Err(DomainError::InvalidFilterRule(_))
    ));
}

#[test]
fn rule_validation_and_scope_checks() {
    let mut rule = sample_rule();
    assert!(rule.validate().is_ok());
    assert!(!rule.stops_processing());
    assert!(rule.applies_to_account(&AccountId::from("acc-1")));
    assert!(rule.is_applicable(&AccountId::from("acc-1"), true));
    assert!(!rule.is_applicable(&AccountId::from("acc-1"), false));

    rule.account_scope = Some(AccountId::from("acc-2"));
    assert!(!rule.applies_to_account(&AccountId::from("acc-1")));
    assert!(rule.applies_to_account(&AccountId::from("acc-2")));
    rule.apply_on_sent = true;
    assert!(rule.is_applicable(&AccountId::from("acc-2"), false));
    rule.enabled = false;
    assert!(!rule.is_applicable(&AccountId::from("acc-2"), true));
    rule.enabled = true;
    rule.actions.push(FilterAction::StopProcessing);
    assert!(rule.stops_processing());

    let base = sample_rule();
    let invalid: Vec<(&str, FilterRule)> = vec![
        (
            "rule id",
            FilterRule {
                id: RuleId::from(" "),
                ..base.clone()
            },
        ),
        (
            "rule name",
            FilterRule {
                name: " ".to_owned(),
                ..base.clone()
            },
        ),
        (
            "condition",
            FilterRule {
                conditions: Vec::new(),
                ..base.clone()
            },
        ),
        (
            "action",
            FilterRule {
                actions: Vec::new(),
                ..base.clone()
            },
        ),
        (
            "account_scope",
            FilterRule {
                account_scope: Some(AccountId::from("")),
                ..base.clone()
            },
        ),
        (
            "condition",
            FilterRule {
                conditions: vec![cond(ConditionField::From, ConditionOp::Equals, " ")],
                ..base
            },
        ),
    ];
    for (needle, probe) in invalid {
        let err = probe.validate().unwrap_err();
        assert!(
            matches!(&err, DomainError::InvalidFilterRule(message) if message.contains(needle)),
            "{needle}: {err}"
        );
    }
}
