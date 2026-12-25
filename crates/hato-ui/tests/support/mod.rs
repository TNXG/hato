//! Shared fixtures and headless interaction helpers for hato-ui integration tests.
#![allow(dead_code)]

use hato_domain::{
    Account, AccountId, AppSettings, AttachmentMeta, ConditionField, ConditionOp, Density,
    DesktopLayout, Draft, EmailAddress, FilterAction, FilterCondition, FilterRule, Folder,
    FolderId, FolderKind, MatchMode, MessageDetail, MessageId, MessageSummary, PgpStatus,
    ProtocolKind, RuleId, Tag, TagId, ThreadId, ThemeMode,
};
use hato_ui::AppState;
use rune::{Key, KeyEvent, Runtime};

pub fn summaries() -> Vec<MessageSummary> {
    vec![
        MessageSummary {
            id: MessageId::new("m-1"), thread_id: ThreadId::new("t-1"),
            account_id: AccountId::new("acc-1"), folder_id: FolderId::new("inbox"),
            from: EmailAddress::new(Some("Aoi"), "aoi@example.org"),
            to: vec![EmailAddress::new(None, "me@example.org")],
            cc: vec![EmailAddress::new(Some("Legal"), "legal@example.org")],
            subject: "项目周报：Washi 主题与阅读体验".to_owned(),
            snippet: "本周完成了三栏布局、阅读面板与移动端适配。".to_owned(),
            sent_at_epoch: 1_735_000_000, display_time: "10:24".to_owned(),
            size_bytes: 48_000, is_read: false, is_starred: false, has_attachments: true,
            thread_count: 2, tags: vec![TagId::new("work")],
            pgp: PgpStatus::Verified { key_id: "ABCD1234EF".to_owned() },
        },
        MessageSummary {
            id: MessageId::new("m-2"), thread_id: ThreadId::new("t-2"),
            account_id: AccountId::new("acc-1"), folder_id: FolderId::new("inbox"),
            from: EmailAddress::new(Some("Kenji"), "kenji@example.org"),
            to: vec![EmailAddress::new(None, "me@example.org")], cc: Vec::new(),
            subject: "Invoice payment reminder".to_owned(),
            snippet: "Please review the attached invoice before Friday.".to_owned(),
            sent_at_epoch: 1_734_990_000, display_time: "09:10".to_owned(),
            size_bytes: 3_200, is_read: false, is_starred: true, has_attachments: false,
            thread_count: 1, tags: vec![TagId::new("work")], pgp: PgpStatus::None,
        },
        MessageSummary {
            id: MessageId::new("m-3"), thread_id: ThreadId::new("t-3"),
            account_id: AccountId::new("acc-1"), folder_id: FolderId::new("archive"),
            from: EmailAddress::new(Some("Legal"), "legal@example.org"),
            to: vec![EmailAddress::new(None, "me@example.org")], cc: Vec::new(),
            subject: "Signed contract".to_owned(),
            snippet: "The countersigned agreement is attached.".to_owned(),
            sent_at_epoch: 1_734_900_000, display_time: "昨天".to_owned(),
            size_bytes: 22_000, is_read: true, is_starred: false, has_attachments: true,
            thread_count: 1, tags: vec![TagId::new("personal")], pgp: PgpStatus::Encrypted,
        },
    ]
}

pub fn detail_for(id: &str) -> MessageDetail {
    let summary = summaries().into_iter().find(|m| m.id.as_str() == id)
        .unwrap_or_else(|| panic!("missing fixture message {id}"));
    let has_attachment = summary.has_attachments;
    let rich = id == "m-1";
    MessageDetail {
        summary,
        body_text: "第一段正文。\n\n第二段正文，介绍阅读体验。".to_owned(),
        body_html: None,
        headers: vec![("Message-ID".to_owned(), format!("<{id}@example.org>"))],
        attachments: if has_attachment {
            vec![AttachmentMeta {
                id: "att-1".to_owned(), filename: "report.pdf".to_owned(),
                mime_type: "application/pdf".to_owned(), size_bytes: 48_000,
            }]
        } else { Vec::new() },
        blocked_remote_images: if rich { 2 } else { 0 },
        quoted_history_count: if rich { 2 } else { 0 },
        quoted_preview: rich.then(|| "> 之前的引用内容".to_owned()),
    }
}

pub fn sample_draft() -> Draft {
    Draft {
        id: "draft-1".to_owned(), account_id: AccountId::new("acc-1"),
        in_reply_to: Some(MessageId::new("m-1")),
        to: vec![EmailAddress::new(Some("Aoi"), "aoi@example.org")],
        cc: vec![EmailAddress::new(Some("Legal"), "legal@example.org")],
        bcc: Vec::new(), subject: "Re: 项目周报".to_owned(),
        body_markdown: "感谢更新，我会在下午查看。".to_owned(),
        quoted_original: Some("> 本周完成了三栏布局。".to_owned()),
        pgp_encrypt: false, pgp_sign: true,
        attachments: vec![AttachmentMeta {
            id: "att-1".to_owned(), filename: "report.pdf".to_owned(),
            mime_type: "application/pdf".to_owned(), size_bytes: 48_000,
        }],
    }
}

pub fn sample_rule() -> FilterRule {
    FilterRule {
        id: RuleId::new("r-1"), name: "Newsletter 归档".to_owned(), enabled: true,
        account_scope: None, match_mode: MatchMode::All,
        conditions: vec![FilterCondition {
            field: ConditionField::From, op: ConditionOp::Contains,
            value: "newsletter".to_owned(),
        }],
        actions: vec![FilterAction::MarkRead],
        apply_on_receive: true, apply_on_sent: false, hit_count: 3,
    }
}

pub fn demo_state() -> AppState {
    let settings = AppSettings {
        theme: ThemeMode::CleanLight, density: Density::Spacious,
        layout: DesktopLayout::ThreePane, block_remote_images: true,
        undo_send_secs: 5, sidebar_collapsed: false,
        oauth_sync_preference: hato_domain::OAuthSyncPreference::Auto,
    };
    AppState {
        settings,
        accounts: vec![Account {
            id: AccountId::new("acc-1"), display_name: "Aoi Tanaka".to_owned(),
            email: "me@example.org".to_owned(), protocol: ProtocolKind::LocalOnly,
            signature: "-- Aoi".to_owned(), server: None,
        }],
        folders: vec![
            Folder { id: FolderId::new("inbox"), account_id: None, name: "收件箱".to_owned(), kind: FolderKind::Inbox, unread_count: 2 },
            Folder { id: FolderId::new("starred"), account_id: None, name: "星标".to_owned(), kind: FolderKind::Starred, unread_count: 0 },
            Folder { id: FolderId::new("drafts"), account_id: None, name: "草稿".to_owned(), kind: FolderKind::Drafts, unread_count: 1 },
            Folder { id: FolderId::new("sent"), account_id: None, name: "已发送".to_owned(), kind: FolderKind::Sent, unread_count: 0 },
            Folder { id: FolderId::new("archive"), account_id: None, name: "归档".to_owned(), kind: FolderKind::Archive, unread_count: 0 },
            Folder { id: FolderId::new("trash"), account_id: None, name: "垃圾箱".to_owned(), kind: FolderKind::Trash, unread_count: 0 },
            Folder { id: FolderId::new("work-projects"), account_id: Some(AccountId::new("acc-1")), name: "Projects".to_owned(), kind: FolderKind::Custom, unread_count: 1 },
        ],
        tags: vec![
            Tag { id: TagId::new("work"), name: "工作".to_owned(), color_hex: "#2f6fed".to_owned() },
            Tag { id: TagId::new("personal"), name: "个人".to_owned(), color_hex: "#3a9d5d".to_owned() },
        ],
        rules: vec![sample_rule()],
        messages: summaries(),
        ..AppState::default()
    }
}

pub fn state_with_open_message() -> AppState {
    let mut state = demo_state();
    let detail = detail_for("m-1");
    state.select_message(detail);
    state
}

pub fn click(rt: &mut Runtime<AppState>, key: &str) {
    rt.frame(0.0);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("clickable key not found: {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

pub fn hover(rt: &mut Runtime<AppState>, key: &str) {
    rt.frame(0.0);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("hoverable key not found: {key}"));
    rt.pointer_move(x, y);
    rt.frame(0.016);
}

pub fn rect(rt: &Runtime<AppState>, key: &str) -> [f32; 4] {
    rt.presented(key).unwrap_or_else(|| panic!("rendered key not found: {key}")).0
}

pub fn refresh(rt: &mut Runtime<AppState>) {
    rt.invalidate();
    rt.frame(0.016);
}

pub fn live(rt: &Runtime<AppState>, key: &str) -> bool {
    rt.elements().into_iter().any(|element| !element.exiting && element.key.as_deref() == Some(key))
}

pub fn element(rt: &Runtime<AppState>, key: &str) -> rune::runtime::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| !element.exiting && element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("rendered element not found: {key}"))
}

/// Focuses `key` with a click and types `text` one character at a time into the real editor.
pub fn type_into(rt: &mut Runtime<AppState>, key: &str, text: &str) {
    click(rt, key);
    for ch in text.chars() {
        rt.key(KeyEvent::from(Key::Text(ch.to_string())));
        rt.frame(0.016);
    }
}
