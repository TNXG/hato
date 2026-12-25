mod common;

use common::{attachment, cond, email, message, rule};
use hato_domain::{
    ConditionField, ConditionOp, FilterRule, MatchMode, MessageDetail,
};
use hato_filter::{evaluate_rules, matches_rule};

fn sample() -> MessageDetail {
    let mut msg = message(
        "m-sample",
        "acc-1",
        email(Some("Aoi Kaze"), "aoi@example.org"),
        "Subject",
        "Quarterly budget review",
    );
    msg.headers = vec![
        ("List-Id".to_owned(), "rust-mail-wg.lists.rust-mail.dev".to_owned()),
        ("From".to_owned(), "Header Sender <header@example.org>".to_owned()),
    ];
    msg
}

#[test]
fn from_and_to_cover_address_name_and_header() {
    let mut msg = sample();
    let from = |op, value: &str| {
        rule(
            "r",
            vec![cond(ConditionField::From, op, value)],
            vec![hato_domain::FilterAction::MarkRead],
        )
    };
    assert!(matches_rule(&from(ConditionOp::Contains, "example.org"), &msg));
    assert!(matches_rule(&from(ConditionOp::Equals, "Aoi Kaze"), &msg));
    assert!(matches_rule(&from(ConditionOp::StartsWith, "aoi@"), &msg));
    assert!(!matches_rule(&from(ConditionOp::EndsWith, ".net"), &msg));

    // Header fallback is only consulted when the summary sender misses.
    msg.summary.from = email(None, "other@example.net");
    assert!(matches_rule(&from(ConditionOp::Contains, "header@"), &msg));

    msg.headers.clear();
    msg.summary.to = vec![email(Some("Lin Zhixia"), "lin@example.org")];
    msg.summary.cc = vec![email(None, "copy@example.org")];
    let to = |value: &str| {
        rule(
            "r",
            vec![cond(ConditionField::To, ConditionOp::Contains, value)],
            vec![hato_domain::FilterAction::MarkRead],
        )
    };
    assert!(matches_rule(&to("lin@example.org"), &msg));
    assert!(matches_rule(&to("Lin Zhixia"), &msg));
    assert!(matches_rule(&to("copy@example.org"), &msg));
    assert!(!matches_rule(&to("missing@example.org"), &msg));
}

#[test]
fn list_id_accepts_full_payload_and_short_identifier() {
    let mut msg = sample();
    let list_rule = |value: &str| {
        rule(
            "r",
            vec![cond(ConditionField::HeaderListId, ConditionOp::Equals, value)],
            vec![hato_domain::FilterAction::MarkRead],
        )
    };
    for value in [
        "rust-mail-wg.lists.rust-mail.dev",
        "rust-mail-wg",
        "RUST-MAIL-WG",
    ] {
        assert!(matches_rule(&list_rule(value), &msg), "{value}");
    }
    msg.headers[0].1 = "\"Rust Mail WG\" <rust-mail-wg.lists.rust-mail.dev>".to_owned();
    assert!(matches_rule(&list_rule("rust-mail-wg"), &msg));
    msg.headers.clear();
    assert!(!matches_rule(&list_rule("rust-mail-wg"), &msg));
}

#[test]
fn match_modes_combine_conditions() {
    let msg = sample();
    let conditions = vec![
        cond(ConditionField::From, ConditionOp::Contains, "aoi"),
        cond(ConditionField::Subject, ConditionOp::Equals, "does not match"),
    ];
    let all = rule("r-all", conditions.clone(), vec![hato_domain::FilterAction::MarkRead]);
    let any = FilterRule {
        match_mode: MatchMode::Any,
        ..rule("r-any", conditions, vec![hato_domain::FilterAction::MarkRead])
    };
    assert!(!matches_rule(&all, &msg));
    assert!(matches_rule(&any, &msg));
    assert!(!evaluate_rules(&[all], &msg).is_match());
    assert!(evaluate_rules(&[any], &msg).is_match());

    let empty_all = rule("r-empty", Vec::new(), vec![hato_domain::FilterAction::MarkRead]);
    assert!(matches_rule(&empty_all, &msg));
    let empty_any = FilterRule {
        match_mode: MatchMode::Any,
        ..empty_all
    };
    assert!(!matches_rule(&empty_any, &msg));
}

#[test]
fn matcher_covers_all_fields_and_operators() {
    let mut msg = message(
        "m-3",
        "acc-work",
        email(Some("Aoi Kaze"), "aoi@example.org"),
        "Your invoice for December",
        "Amount due: 128 CNY",
    );
    msg.summary.to = vec![email(Some("Lin Zhixia"), "lin@example.org")];
    msg.summary.cc = vec![email(None, "copy@example.org")];
    msg.attachments = vec![attachment("att-1", "invoice.pdf")];
    msg.headers = vec![("List-Id".to_owned(), "billing.lists.example.org".to_owned())];

    let hit = |msg: &MessageDetail, field, op, value: &str| {
        let r = rule("r", vec![cond(field, op, value)], vec![hato_domain::FilterAction::MarkRead]);
        matches_rule(&r, msg)
    };
    assert!(hit(&msg, ConditionField::From, ConditionOp::EndsWith, "example.org"));
    assert!(hit(&msg, ConditionField::To, ConditionOp::Contains, "copy@"));
    assert!(hit(&msg, ConditionField::Subject, ConditionOp::Contains, "INVOICE"));
    assert!(hit(&msg, ConditionField::HeaderListId, ConditionOp::Equals, "billing"));
    assert!(hit(&msg, ConditionField::Body, ConditionOp::StartsWith, "Amount due"));
    assert!(hit(&msg, ConditionField::HasAttachment, ConditionOp::IsTrue, ""));
    assert!(!hit(&msg, ConditionField::HasAttachment, ConditionOp::Equals, "false"));
    assert!(!hit(&msg, ConditionField::Body, ConditionOp::Contains, "missing"));

    // Body falls back to the html payload when the text body is empty.
    msg.body_text = "   ".to_owned();
    msg.body_html = Some("<p>Html only budget</p>".to_owned());
    assert!(hit(&msg, ConditionField::Body, ConditionOp::Contains, "budget"));
    assert!(hit(&msg, ConditionField::Body, ConditionOp::Contains, "html only"));
}

#[test]
fn attachment_flag_derives_from_attachment_list_too() {
    let mut msg = sample();
    let r = rule(
        "r",
        vec![cond(ConditionField::HasAttachment, ConditionOp::IsTrue, "")],
        vec![hato_domain::FilterAction::MarkRead],
    );
    assert!(!matches_rule(&r, &msg));
    msg.attachments = vec![attachment("att-1", "report.pdf")];
    assert!(matches_rule(&r, &msg));
}
