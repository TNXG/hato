#![forbid(unsafe_code)]

use std::collections::HashSet;

use hato_domain::*;
use serde::{Deserialize, Serialize};

#[test]
fn id_newtypes_round_trip_and_display() {
    let account = AccountId::new("acc-1");
    assert_eq!(account.as_str(), "acc-1");
    assert_eq!(account.to_string(), "acc-1");
    assert_eq!(account.as_ref(), "acc-1");
    assert_eq!(account.clone().into_string(), "acc-1");
    assert_eq!(AccountId::from("acc-1"), account);
    assert_eq!(AccountId::from("acc-1".to_owned()), account);
    assert!(!account.is_blank());
    assert!(AccountId::new("   ").is_blank());
    let rendered = [
        FolderId::from("a").to_string(),
        MessageId::from("a").to_string(),
        ThreadId::from("a").to_string(),
        RuleId::from("a").to_string(),
        TagId::from("a").to_string(),
    ];
    assert_eq!(rendered.join(","), "a,a,a,a,a");
}

#[test]
fn ids_are_ordered_and_hashable() {
    let mut ids: Vec<MessageId> = ["m-3", "m-1", "m-2"].map(MessageId::from).to_vec();
    ids.sort();
    assert_eq!(
        ids,
        vec![
            MessageId::from("m-1"),
            MessageId::from("m-2"),
            MessageId::from("m-3")
        ]
    );
    let unique: HashSet<TagId> = [TagId::from("x"), TagId::from("x"), TagId::from("y")]
        .into_iter()
        .collect();
    assert_eq!(unique.len(), 2);
}

#[test]
fn domain_errors_render_actionable_messages() {
    let err = DomainError::EmptyField {
        field: "account.id",
    };
    assert_eq!(err.to_string(), "field 'account.id' must not be empty");
    let err = DomainError::InvalidEmailAddress("nope".to_owned());
    assert!(err.to_string().contains("nope"));
    let err = DomainError::InvalidHexColor("#zzzzzz".to_owned());
    assert!(err.to_string().contains("#zzzzzz"));
    let samples = [
        DomainError::InvalidFilterCondition("x".into()),
        DomainError::InvalidFilterRule("x".into()),
        DomainError::InvalidMessage("x".into()),
        DomainError::InvalidSettings("x".into()),
    ];
    for sample in samples {
        assert!(sample.to_string().contains('x'));
    }
}

#[test]
fn public_types_expose_serde_bounds() {
    fn assert_serde<T: Serialize + for<'de> Deserialize<'de>>() {}
    assert_serde::<AccountId>();
    assert_serde::<FolderId>();
    assert_serde::<MessageId>();
    assert_serde::<ThreadId>();
    assert_serde::<RuleId>();
    assert_serde::<TagId>();
    assert_serde::<Account>();
    assert_serde::<EmailAddress>();
    assert_serde::<Folder>();
    assert_serde::<Tag>();
    assert_serde::<ProtocolKind>();
    assert_serde::<FolderKind>();
    assert_serde::<MessageSummary>();
    assert_serde::<MessageDetail>();
    assert_serde::<Draft>();
    assert_serde::<AttachmentMeta>();
    assert_serde::<PgpStatus>();
    assert_serde::<FilterRule>();
    assert_serde::<FilterCondition>();
    assert_serde::<FilterAction>();
    assert_serde::<MatchMode>();
    assert_serde::<ConditionField>();
    assert_serde::<ConditionOp>();
    assert_serde::<AppSettings>();
    assert_serde::<ThemeMode>();
    assert_serde::<DesktopLayout>();
    assert_serde::<FilterTab>();
}
