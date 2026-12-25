#![forbid(unsafe_code)]
#![allow(dead_code)]

mod builder;
mod messages;
mod rules;

use hato_domain::{
    Account, AccountId, AccountServerConfig, AttachmentMeta, AuthMethod, Draft, EmailAddress,
    FilterRule, FilterTab, Folder, FolderId, FolderKind, ImapConfig, MessageDetail, MessageId,
    MessageSummary, PgpStatus, ProtocolKind, SmtpConfig, Tag, TagId, ThreadId, TlsMode,
};
use hato_store::MailStore;

pub const ACCOUNT_PERSONAL: &str = "acc-personal";
pub const ACCOUNT_WORK: &str = "acc-work";

pub fn empty_store() -> MailStore {
    MailStore::open_in_memory().expect("open in-memory store")
}

pub fn sample_server_config() -> AccountServerConfig {
    AccountServerConfig {
        username: "lin.zhixia@fastmail.com".to_owned(),
        imap: ImapConfig {
            host: "imap.fastmail.com".to_owned(),
            port: 993,
            tls: TlsMode::ImplicitTls,
        },
        smtp: SmtpConfig {
            host: "smtp.fastmail.com".to_owned(),
            port: 465,
            tls: TlsMode::ImplicitTls,
        },
        auth: AuthMethod::Password,
    }
}

pub fn sample_account(id: &str) -> Account {
    Account {
        id: AccountId::from(id),
        display_name: "林知夏".to_owned(),
        email: format!("{id}@example.org"),
        protocol: ProtocolKind::ImapSmtp,
        signature: "林知夏".to_owned(),
        server: Some(sample_server_config()),
    }
}

pub fn sample_account_without_server(id: &str) -> Account {
    Account {
        id: AccountId::from(id),
        display_name: "本地账号".to_owned(),
        email: format!("{id}@example.org"),
        protocol: ProtocolKind::LocalOnly,
        signature: String::new(),
        server: None,
    }
}

pub fn sample_folder(
    id: &str,
    account_id: Option<&str>,
    name: &str,
    kind: FolderKind,
) -> Folder {
    Folder {
        id: FolderId::from(id),
        account_id: account_id.map(AccountId::from),
        name: name.to_owned(),
        kind,
        unread_count: 0,
    }
}

pub fn sample_tag(id: &str, name: &str, color_hex: &str) -> Tag {
    Tag {
        id: TagId::from(id),
        name: name.to_owned(),
        color_hex: color_hex.to_owned(),
    }
}

fn sample_folders() -> Vec<Folder> {
    vec![
        sample_folder("inbox", Some(ACCOUNT_PERSONAL), "收件箱", FolderKind::Inbox),
        sample_folder("starred", Some(ACCOUNT_PERSONAL), "星标", FolderKind::Starred),
        sample_folder("drafts", Some(ACCOUNT_PERSONAL), "草稿", FolderKind::Drafts),
        sample_folder("sent", Some(ACCOUNT_PERSONAL), "已发送", FolderKind::Sent),
        sample_folder("archive", Some(ACCOUNT_PERSONAL), "归档", FolderKind::Archive),
        sample_folder("trash", Some(ACCOUNT_PERSONAL), "垃圾箱", FolderKind::Trash),
    ]
}

fn sample_tags() -> Vec<Tag> {
    vec![
        sample_tag("tag-work", "工作", "#2563eb"),
        sample_tag("tag-important", "重要", "#dc2626"),
        sample_tag("tag-reply", "待回复", "#d97706"),
        sample_tag("tag-oss", "开源", "#059669"),
        sample_tag("tag-billing", "账单", "#7c3aed"),
        sample_tag("tag-security", "安全", "#991b1b"),
    ]
}

/// Populate an in-memory store exclusively through public `MailStore` APIs.
pub fn fixture_store() -> MailStore {
    let store = empty_store();
    for account in [
        sample_account(ACCOUNT_PERSONAL),
        sample_account_without_server(ACCOUNT_WORK),
    ] {
        store.upsert_account(&account).expect("upsert account");
    }
    for folder in sample_folders() {
        store.upsert_folder(&folder).expect("upsert folder");
    }
    for tag in sample_tags() {
        store.upsert_tag(&tag).expect("upsert tag");
    }
    for rule in rules::fixture_rules() {
        store.upsert_rule(&rule).expect("upsert rule");
    }
    for message in messages::fixture_messages() {
        store.upsert_message(&message).expect("upsert message");
    }
    store
}

pub fn sample_message(id: &str) -> MessageDetail {
    MessageDetail {
        summary: MessageSummary {
            id: MessageId::from(id),
            thread_id: ThreadId::from(format!("thread-{id}")),
            account_id: AccountId::from(ACCOUNT_PERSONAL),
            folder_id: FolderId::from("inbox"),
            from: EmailAddress::new(Some("Aoi Kaze"), "aoi@example.org"),
            to: vec![EmailAddress::new(Some("林知夏"), "lin.zhixia@fastmail.com")],
            cc: vec![EmailAddress::new(None, "cc@example.org")],
            subject: format!("Test message {id}"),
            snippet: format!("Snippet for {id}"),
            sent_at_epoch: 1_790_000_000,
            display_time: "11:05".to_owned(),
            size_bytes: 4096,
            is_read: false,
            is_starred: false,
            has_attachments: true,
            thread_count: 1,
            tags: vec![TagId::from("tag-oss")],
            pgp: PgpStatus::Verified {
                key_id: "KEY123".to_owned(),
            },
        },
        body_text: format!("Body text for {id} with zebrakeyword"),
        body_html: Some(format!("<p>Body for {id}</p>")),
        headers: vec![(
            "Message-ID".to_owned(),
            format!("<{id}@example.org>"),
        )],
        attachments: vec![AttachmentMeta {
            id: "att-1".to_owned(),
            filename: "note.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            size_bytes: 128,
        }],
        blocked_remote_images: 2,
        quoted_history_count: 1,
        quoted_preview: Some("> earlier message".to_owned()),
    }
}

pub fn sample_draft(id: &str) -> Draft {
    Draft {
        id: id.to_owned(),
        account_id: AccountId::from(ACCOUNT_PERSONAL),
        in_reply_to: Some(MessageId::from("m-zhou-exhibition")),
        to: vec![EmailAddress::new(
            Some("周明轩"),
            "mingxuan.zhou@example.com",
        )],
        cc: vec![EmailAddress::new(None, "cc@example.com")],
        bcc: vec![EmailAddress::new(None, "bcc@example.com")],
        subject: "Re: 周末一起去看展吗？".to_owned(),
        body_markdown: "好呀，周六见！".to_owned(),
        quoted_original: Some("> 知夏，周六下午上海博物馆有个宋代书画特展".to_owned()),
        pgp_encrypt: false,
        pgp_sign: true,
        attachments: vec![AttachmentMeta {
            id: "att-draft".to_owned(),
            filename: "plan.md".to_owned(),
            mime_type: "text/markdown".to_owned(),
            size_bytes: 256,
        }],
    }
}

pub fn sample_rule(id: &str) -> FilterRule {
    rules::scoped_rule(id)
}

pub fn folder_unread(store: &MailStore, folder_id: &str) -> u32 {
    store
        .list_folders()
        .expect("folders")
        .into_iter()
        .find(|f| f.id == FolderId::from(folder_id))
        .map(|f| f.unread_count)
        .unwrap_or(u32::MAX)
}

pub fn list_ids(store: &MailStore, folder: Option<&FolderId>, tab: FilterTab) -> Vec<String> {
    store
        .list_messages(folder, None, tab, "")
        .expect("list")
        .into_iter()
        .map(|m| m.id.0)
        .collect()
}
