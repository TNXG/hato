#![forbid(unsafe_code)]
#![allow(dead_code)]

use hato_domain::{
    AccountId, ConditionField, ConditionOp, FilterAction, FilterCondition, FilterRule, FolderId,
    MatchMode, RuleId, TagId,
};

fn cond(field: ConditionField, op: ConditionOp, value: &str) -> FilterCondition {
    FilterCondition {
        field,
        op,
        value: value.to_owned(),
    }
}

fn rule(
    id: &str,
    name: &str,
    conditions: Vec<FilterCondition>,
    actions: Vec<FilterAction>,
    hit_count: u32,
) -> FilterRule {
    FilterRule {
        id: RuleId::from(id),
        name: name.to_owned(),
        enabled: true,
        account_scope: None,
        match_mode: MatchMode::All,
        conditions,
        actions,
        apply_on_receive: true,
        apply_on_sent: false,
        hit_count,
    }
}

pub(crate) fn fixture_rules() -> Vec<FilterRule> {
    vec![
        rule(
            "rule-github-notch",
            "GitHub 通知加开源标签",
            vec![cond(ConditionField::From, ConditionOp::Contains, "github.com")],
            vec![
                FilterAction::AddTag(TagId::from("tag-oss")),
                FilterAction::AddTag(TagId::from("tag-work")),
            ],
            18,
        ),
        rule(
            "rule-arch-security",
            "Arch 安全公告加星标",
            vec![cond(
                ConditionField::From,
                ConditionOp::Contains,
                "arch-security",
            )],
            vec![
                FilterAction::AddTag(TagId::from("tag-security")),
                FilterAction::AddTag(TagId::from("tag-important")),
                FilterAction::Star,
            ],
            7,
        ),
        rule(
            "rule-fastmail-billing",
            "Fastmail 账单归档",
            vec![
                cond(ConditionField::From, ConditionOp::Contains, "fastmail.com"),
                cond(ConditionField::Subject, ConditionOp::Contains, "invoice"),
            ],
            vec![
                FilterAction::AddTag(TagId::from("tag-billing")),
                FilterAction::MoveToFolder(FolderId::from("archive")),
            ],
            12,
        ),
        rule(
            "rule-rust-mail-wg",
            "Rust Mail WG 归档",
            vec![cond(
                ConditionField::HeaderListId,
                ConditionOp::Equals,
                "rust-mail-wg",
            )],
            vec![
                FilterAction::AddTag(TagId::from("tag-oss")),
                FilterAction::MoveToFolder(FolderId::from("archive")),
                FilterAction::StopProcessing,
            ],
            31,
        ),
    ]
}

pub(crate) fn scoped_rule(id: &str) -> FilterRule {
    FilterRule {
        account_scope: Some(AccountId::from("acc-work")),
        ..rule(
            id,
            &format!("Rule {id}"),
            vec![
                cond(ConditionField::Subject, ConditionOp::Contains, "urgent"),
                cond(ConditionField::HasAttachment, ConditionOp::IsTrue, ""),
            ],
            vec![
                FilterAction::AddTag(TagId::from("tag-important")),
                FilterAction::MoveToFolder(FolderId::from("archive")),
                FilterAction::MarkRead,
                FilterAction::StopProcessing,
            ],
            3,
        )
    }
}
