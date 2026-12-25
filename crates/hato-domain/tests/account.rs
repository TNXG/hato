#![forbid(unsafe_code)]

use hato_domain::*;

fn email(name: Option<&str>, address: &str) -> EmailAddress {
    EmailAddress::new(name, address)
}

#[test]
fn protocol_kind_and_display() {
    assert_eq!(ProtocolKind::default(), ProtocolKind::LocalOnly);
    assert_eq!(ProtocolKind::ImapSmtp.to_string(), "imap_smtp");
    assert_eq!(ProtocolKind::Jmap.as_str(), "jmap");
    assert!(ProtocolKind::ImapSmtp.is_remote() && ProtocolKind::Jmap.is_remote());
    assert!(!ProtocolKind::LocalOnly.is_remote());
}

#[test]
fn email_display_short_label_and_validation() {
    let named = email(Some("  Aoi Kaze  "), "aoi@example.org");
    assert_eq!(named.name.as_deref(), Some("Aoi Kaze"));
    assert_eq!(
        (named.short_label(), named.to_string().as_str()),
        ("Aoi Kaze", "Aoi Kaze <aoi@example.org>")
    );
    let bare = email(None, "me@example.org");
    assert_eq!(
        (bare.short_label(), bare.to_string().as_str()),
        ("me@example.org", "me@example.org")
    );
    let blank = email(Some("   "), "blank@example.org");
    assert_eq!(blank.name, None);
    assert_eq!(blank.short_label(), "blank@example.org");
    for valid in ["a@b", "first.last+tag@example.org", "x@sub.domain.co"] {
        assert!(email(None, valid).validate().is_ok(), "{valid}");
    }
    for invalid in [
        "", "a", "a@", "@b", "a b@c", "a@b c", "a@@b", "a@b@c", " a@b", "a@b ", "a@.b", "a@b.",
    ] {
        assert_eq!(
            email(None, invalid).validate().unwrap_err(),
            DomainError::InvalidEmailAddress(invalid.to_owned()),
            "{invalid}"
        );
    }
}

#[test]
fn account_validation_and_formatted_address() {
    let account = Account {
        id: AccountId::from("acc-1"),
        display_name: "Aoi".to_owned(),
        email: "aoi@example.org".to_owned(),
        protocol: ProtocolKind::ImapSmtp,
        signature: "Best".to_owned(),
        server: None,
    };
    assert!(account.validate().is_ok());
    assert_eq!(account.formatted_address(), "Aoi <aoi@example.org>");
    let empty_id = Account {
        id: AccountId::from(" "),
        ..account.clone()
    };
    assert_eq!(
        empty_id.validate(),
        Err(DomainError::EmptyField { field: "account.id" })
    );
    let empty_name = Account {
        display_name: "  ".to_owned(),
        ..account.clone()
    };
    assert_eq!(
        empty_name.validate(),
        Err(DomainError::EmptyField {
            field: "account.display_name"
        })
    );
    let bad_email = Account {
        email: "not-an-address".to_owned(),
        ..account
    };
    assert_eq!(
        bad_email.validate(),
        Err(DomainError::InvalidEmailAddress(
            "not-an-address".to_owned()
        ))
    );
}

#[test]
fn folder_validation_and_kind_helpers() {
    let folder = Folder {
        id: FolderId::from("inbox"),
        account_id: Some(AccountId::from("acc-1")),
        name: "Inbox".to_owned(),
        kind: FolderKind::Inbox,
        unread_count: 3,
    };
    assert!(folder.validate().is_ok());
    assert!(folder.has_unread());
    assert!(FolderKind::Inbox.is_system());
    assert!(!FolderKind::Custom.is_system());
    assert_eq!(FolderKind::Trash.to_string(), "trash");
    assert_eq!(FolderKind::default(), FolderKind::Custom);
    let bad_id = Folder {
        id: FolderId::from(""),
        ..folder.clone()
    };
    assert_eq!(
        bad_id.validate(),
        Err(DomainError::EmptyField { field: "folder.id" })
    );
    let bad_name = Folder {
        name: " ".to_owned(),
        ..folder
    };
    assert_eq!(
        bad_name.validate(),
        Err(DomainError::EmptyField { field: "folder.name" })
    );
}

#[test]
fn tag_validation_and_rgb_parsing() {
    let tag = Tag::new("t-1", "Work", "#ff8800").unwrap();
    assert!(tag.validate().is_ok());
    assert_eq!(tag.rgb(), Some((0xff, 0x88, 0x00)));
    assert_eq!(
        Tag::new("t-1", "Work", "#FFFFFF").unwrap().rgb(),
        Some((255, 255, 255))
    );
    for color in ["ff8800", "#ff88", "#gggggg"] {
        assert_eq!(
            Tag::new("t-2", "x", color).unwrap_err(),
            DomainError::InvalidHexColor(color.to_owned())
        );
    }
    assert_eq!(
        Tag::new(" ", "x", "#ffffff").unwrap_err(),
        DomainError::EmptyField { field: "tag.id" }
    );
    assert_eq!(
        Tag::new("t-1", " ", "#ffffff").unwrap_err(),
        DomainError::EmptyField { field: "tag.name" }
    );
    let broken = Tag {
        id: TagId::from("t"),
        name: "x".to_owned(),
        color_hex: "#12345é".to_owned(),
    };
    assert_eq!(broken.rgb(), None);
}
