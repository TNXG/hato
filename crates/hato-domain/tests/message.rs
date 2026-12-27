#![forbid(unsafe_code)]

use hato_domain::*;

fn email(name: Option<&str>, address: &str) -> EmailAddress {
    EmailAddress::new(name, address)
}

fn sample_summary(id: &str) -> MessageSummary {
    MessageSummary {
        id: MessageId::new(id),
        thread_id: ThreadId::new("thread-1"),
        account_id: AccountId::new("acc-1"),
        folder_id: FolderId::new("inbox"),
        from: email(Some("Aoi"), "aoi@example.org"),
        to: vec![email(None, "me@example.org")],
        cc: Vec::new(),
        subject: "Hello".to_owned(),
        snippet: "snippet".to_owned(),
        sent_at_epoch: 1_700_000_000,
        display_time: "10:24".to_owned(),
        size_bytes: 2048,
        is_read: false,
        is_starred: false,
        has_attachments: false,
        thread_count: 1,
        tags: Vec::new(),
        pgp: PgpStatus::None,
    }
}

fn attachment() -> AttachmentMeta {
    AttachmentMeta {
        id: "att-1".to_owned(),
        filename: "report.tar.gz".to_owned(),
        mime_type: "application/gzip".to_owned(),
        size_bytes: 1024,
    }
}

fn detail() -> MessageDetail {
    let headers = vec![
        ("From".to_owned(), "aoi@example.org".to_owned()),
        ("from".to_owned(), "duplicate@example.org".to_owned()),
    ];
    MessageDetail {
        summary: sample_summary("m-1"),
        body_text: "Hello there".to_owned(),
        body_html: Some("<p>Hello there</p>".to_owned()),
        headers,
        attachments: vec![attachment()],
        blocked_remote_images: 2,
        quoted_history_count: 0,
        quoted_preview: None,
    }
}

fn draft() -> Draft {
    Draft {
        id: "d-1".to_owned(),
        account_id: AccountId::from("acc-1"),
        in_reply_to: Some(MessageId::from("m-1")),
        to: vec![email(Some("Aoi"), "aoi@example.org")],
        cc: Vec::new(),
        bcc: Vec::new(),
        subject: "Re: Hello".to_owned(),
        body_markdown: "Thanks!".to_owned(),
        quoted_original: Some("> Hello".to_owned()),
        pgp_encrypt: false,
        pgp_sign: true,
        attachments: Vec::new(),
    }
}

#[test]
fn remote_ids_preserve_exact_mailboxes_and_share_gmail_label_identity() {
    let imap = MessageId::from("imap:5:acc:1:7:归:档:88:19");
    assert_eq!(RemoteMessageRef::from_id(&imap), Some(RemoteMessageRef::Imap {
        account: "acc:1", mailbox: "归:档", uid_validity: 88, uid: 19,
    }));
    let inbox = MessageId::from("gmail:a1");
    let label = MessageId::from("gmail-folder:7:甲:乙:a1");
    assert_eq!(RemoteMessageRef::from_id(&inbox), Some(RemoteMessageRef::Gmail("a1")));
    assert_eq!(RemoteMessageRef::from_id(&label), RemoteMessageRef::from_id(&inbox));
    for invalid in ["imap:5:acc:1:6:归:档:88:19", "imap:5:acc:1:7:归:档:0:19", "gmail:", "local:a1"] {
        assert_eq!(RemoteMessageRef::from_id(&MessageId::from(invalid)), None);
    }
}

#[test]
fn pgp_status_helpers() {
    assert_eq!(PgpStatus::default(), PgpStatus::None);
    assert!(!PgpStatus::None.is_encrypted());
    assert!(!PgpStatus::Unverified.is_verified());
    assert!(PgpStatus::Encrypted.is_encrypted());
    let verified = PgpStatus::Verified {
        key_id: "ABCD".to_owned(),
    };
    assert!(verified.is_verified() && !verified.is_encrypted());
}

#[test]
fn attachment_validation_and_extensions() {
    let att = attachment();
    assert!(att.validate().is_ok());
    for (name, expected) in [
        ("archive.TAR.GZ", Some("GZ")),
        ("photo.jpeg", Some("jpeg")),
        (".bashrc", None),
        ("README", None),
        ("trailing.", None),
    ] {
        let probe = AttachmentMeta {
            filename: name.to_owned(),
            ..att.clone()
        };
        assert_eq!(probe.extension(), expected, "{name}");
    }
    let bad_id = AttachmentMeta {
        id: " ".to_owned(),
        ..att.clone()
    };
    assert_eq!(
        bad_id.validate(),
        Err(DomainError::EmptyField {
            field: "attachment.id"
        })
    );
    let bad_name = AttachmentMeta {
        filename: String::new(),
        ..att.clone()
    };
    assert_eq!(
        bad_name.validate(),
        Err(DomainError::EmptyField {
            field: "attachment.filename"
        })
    );
    let bad_mime = AttachmentMeta {
        mime_type: "  ".to_owned(),
        ..att
    };
    assert_eq!(
        bad_mime.validate(),
        Err(DomainError::EmptyField {
            field: "attachment.mime_type"
        })
    );
}

#[test]
fn summary_validation_and_flags() {
    let mut summary = sample_summary("m-1");
    assert!(summary.validate().is_ok());
    assert!(summary.is_unread() && !summary.is_threaded());
    summary.is_read = true;
    summary.thread_count = 3;
    summary.tags.push(TagId::from("work"));
    assert!(!summary.is_unread() && summary.is_threaded());
    assert!(summary.has_tag(&TagId::from("work")) && !summary.has_tag(&TagId::from("other")));

    let bad_id = MessageSummary {
        id: MessageId::from(" "),
        ..summary.clone()
    };
    assert_eq!(
        bad_id.validate(),
        Err(DomainError::EmptyField {
            field: "message.id"
        })
    );
    let mut bad_from = summary.clone();
    bad_from.from.address = "broken".to_owned();
    assert!(
        matches!(bad_from.validate(), Err(DomainError::InvalidMessage(m)) if m.contains("from"))
    );
    let mut bad_cc = summary.clone();
    bad_cc.cc.push(email(None, "bad address"));
    assert!(
        matches!(bad_cc.validate(), Err(DomainError::InvalidMessage(m)) if m.contains("recipient"))
    );
    let bad_thread = MessageSummary {
        thread_count: 0,
        ..summary
    };
    assert!(matches!(
        bad_thread.validate(),
        Err(DomainError::InvalidMessage(_))
    ));
}

#[test]
fn detail_validation_reader_text_and_headers() {
    let mut msg = detail();
    assert!(msg.validate().is_ok());
    assert_eq!(msg.reader_text(), "Hello there");
    assert_eq!(msg.header("FROM"), Some("aoi@example.org"));
    assert_eq!(msg.header("X-Missing"), None);
    msg.body_text = "   ".to_owned();
    assert_eq!(msg.reader_text(), "snippet");

    msg.quoted_history_count = 1;
    assert!(matches!(msg.validate(), Err(DomainError::InvalidMessage(_))));
    msg.quoted_preview = Some("  ".to_owned());
    assert!(matches!(msg.validate(), Err(DomainError::InvalidMessage(_))));
    msg.quoted_preview = Some("> earlier".to_owned());
    assert!(msg.validate().is_ok());
    let bad_att = MessageDetail {
        attachments: vec![AttachmentMeta {
            id: String::new(),
            ..attachment()
        }],
        ..msg
    };
    assert_eq!(
        bad_att.validate(),
        Err(DomainError::EmptyField {
            field: "attachment.id"
        })
    );
}

#[test]
fn draft_validation_and_send_requirements() {
    let mut draft = draft();
    assert!(draft.validate().is_ok() && draft.validate_for_send().is_ok());
    assert_eq!(draft.recipient_count(), 1);
    draft.bcc.push(email(None, "copy@example.org"));
    assert_eq!(draft.recipient_count(), 2);

    let empty_id = Draft {
        id: String::new(),
        ..draft.clone()
    };
    assert_eq!(
        empty_id.validate(),
        Err(DomainError::EmptyField { field: "draft.id" })
    );
    let empty_account = Draft {
        account_id: AccountId::from(" "),
        ..draft.clone()
    };
    assert_eq!(
        empty_account.validate(),
        Err(DomainError::EmptyField {
            field: "draft.account_id"
        })
    );
    let mut bad_cc = draft.clone();
    bad_cc.cc.push(email(None, "not-valid"));
    assert!(matches!(bad_cc.validate(), Err(DomainError::InvalidMessage(_))));

    let no_recipients = Draft {
        to: Vec::new(),
        cc: Vec::new(),
        bcc: Vec::new(),
        ..draft.clone()
    };
    assert!(
        matches!(no_recipients.validate_for_send(), Err(DomainError::InvalidMessage(m)) if m.contains("no recipients"))
    );
    let mut empty_body = draft;
    empty_body.body_markdown = "   ".to_owned();
    assert!(
        matches!(empty_body.validate_for_send(), Err(DomainError::InvalidMessage(m)) if m.contains("neither body"))
    );
    empty_body.attachments.push(attachment());
    assert!(empty_body.validate_for_send().is_ok());
}
