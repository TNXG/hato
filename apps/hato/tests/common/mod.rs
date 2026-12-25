#![forbid(unsafe_code)]
#![allow(dead_code)]

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::controller::HatoController;
use hato_domain::{
    Account, AccountId, AccountServerConfig, AuthMethod, Draft, EmailAddress, FolderId, ImapConfig,
    MessageDetail, MessageId, MessageSummary, PgpStatus, ProtocolKind, SmtpConfig, ThreadId,
    TlsMode,
};

pub fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let dir = std::env::temp_dir().join(format!("hato-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

pub fn add_account(controller: &HatoController, id: &str) -> AccountId {
    let account = Account {
        id: AccountId::from(id),
        display_name: "Lin".to_owned(),
        email: "lin@example.com".to_owned(),
        protocol: ProtocolKind::LocalOnly,
        signature: String::new(),
        server: None,
    };
    controller.store().upsert_account(&account).expect("account");
    controller.store().ensure_default_folders(&account.id).expect("folders");
    account.id
}

pub fn remote_account(id: &str, email: &str) -> Account {
    Account {
        id: AccountId::from(id),
        display_name: "Lin".to_owned(),
        email: email.to_owned(),
        protocol: ProtocolKind::ImapSmtp,
        signature: String::new(),
        server: Some(AccountServerConfig {
            username: email.to_owned(),
            imap: ImapConfig { host: "127.0.0.1".to_owned(), port: 1, tls: TlsMode::ImplicitTls },
            smtp: SmtpConfig { host: "127.0.0.1".to_owned(), port: 1, tls: TlsMode::ImplicitTls },
            auth: AuthMethod::Password,
        }),
    }
}

pub fn message(account_id: &AccountId, folder_id: &FolderId, id: &str, subject: &str) -> MessageDetail {
    let summary = MessageSummary {
        id: MessageId::from(id),
        thread_id: ThreadId::new(format!("thread-{id}")),
        account_id: account_id.clone(),
        folder_id: folder_id.clone(),
        from: EmailAddress::new(Some("GitHub"), "notifications@github.com"),
        to: vec![EmailAddress::new(None, "lin@example.com")],
        cc: Vec::new(),
        subject: subject.to_owned(),
        snippet: format!("Snippet for {subject}"),
        sent_at_epoch: 1_700_000_000,
        display_time: "09:00".to_owned(),
        size_bytes: 128,
        is_read: false,
        is_starred: false,
        has_attachments: false,
        thread_count: 1,
        tags: Vec::new(),
        pgp: PgpStatus::None,
    };
    MessageDetail {
        summary,
        body_text: format!("Body of {subject}"),
        body_html: None,
        headers: vec![("Subject".to_owned(), subject.to_owned())],
        attachments: Vec::new(),
        blocked_remote_images: 0,
        quoted_history_count: 0,
        quoted_preview: None,
    }
}

pub fn simple_draft(account_id: &AccountId, id: &str) -> Draft {
    draft(account_id, id, vec![EmailAddress::new(Some("Bob"), "bob@example.com")], "Body")
}

pub fn draft(account_id: &AccountId, id: &str, to: Vec<EmailAddress>, body: &str) -> Draft {
    Draft {
        id: id.to_owned(),
        account_id: account_id.clone(),
        in_reply_to: Some(MessageId::from("orig-1")),
        to,
        cc: Vec::new(),
        bcc: Vec::new(),
        subject: "你好".to_owned(),
        body_markdown: body.to_owned(),
        quoted_original: Some("> quoted".to_owned()),
        pgp_encrypt: false,
        pgp_sign: false,
        attachments: Vec::new(),
    }
}
