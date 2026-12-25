#![allow(dead_code)]

use hato_domain::{
    Account, AccountId, AttachmentMeta, ConditionField, ConditionOp, EmailAddress, FilterAction,
    FilterCondition, FilterRule, FolderId, MatchMode, MessageDetail, MessageId, MessageSummary,
    PgpStatus, ProtocolKind, RuleId, Tag, TagId, ThreadId,
};
use hato_store::MailStore;

const WORK_ACCOUNT: &str = "acc-work";

const TAGS: [(&str, &str, &str); 4] = [
    ("tag-billing", "Billing", "#3366cc"),
    ("tag-oss", "OSS", "#2e7d32"),
    ("tag-security", "Security", "#c62828"),
    ("tag-important", "Important", "#ef6c00"),
];

pub fn email(name: Option<&str>, address: &str) -> EmailAddress {
    EmailAddress::new(name, address)
}

pub fn cond(field: ConditionField, op: ConditionOp, value: &str) -> FilterCondition {
    FilterCondition {
        field,
        op,
        value: value.to_owned(),
    }
}

pub fn rule(
    id: &str,
    conditions: Vec<FilterCondition>,
    actions: Vec<FilterAction>,
) -> FilterRule {
    FilterRule {
        id: RuleId::from(id),
        name: format!("Rule {id}"),
        enabled: true,
        account_scope: None,
        match_mode: MatchMode::All,
        conditions,
        actions,
        apply_on_receive: true,
        apply_on_sent: false,
        hit_count: 0,
    }
}

pub fn message(
    id: &str,
    account_id: &str,
    from: EmailAddress,
    subject: &str,
    body: &str,
) -> MessageDetail {
    let snippet: String = body.chars().take(80).collect();
    MessageDetail {
        summary: MessageSummary {
            id: MessageId::from(id),
            thread_id: ThreadId::from(format!("t-{id}")),
            account_id: AccountId::from(account_id),
            folder_id: FolderId::from("inbox"),
            from,
            to: vec![email(None, "recipient@example.org")],
            cc: Vec::new(),
            subject: subject.to_owned(),
            snippet,
            sent_at_epoch: 1_700_000_000,
            display_time: "12:00".to_owned(),
            size_bytes: body.len() as u64,
            is_read: false,
            is_starred: false,
            has_attachments: false,
            thread_count: 1,
            tags: Vec::new(),
            pgp: PgpStatus::None,
        },
        body_text: body.to_owned(),
        body_html: None,
        headers: Vec::new(),
        attachments: Vec::new(),
        blocked_remote_images: 0,
        quoted_history_count: 0,
        quoted_preview: None,
    }
}

pub fn attachment(id: &str, filename: &str) -> AttachmentMeta {
    AttachmentMeta {
        id: id.to_owned(),
        filename: filename.to_owned(),
        mime_type: "application/pdf".to_owned(),
        size_bytes: 42,
    }
}

fn with_hits(mut rule: FilterRule, hit_count: u32) -> FilterRule {
    rule.hit_count = hit_count;
    rule
}

fn place(msg: &mut MessageDetail, folder_kind: &str) {
    msg.summary.folder_id = work_folder(folder_kind);
}

fn label(msg: &mut MessageDetail, tags: &[&str]) {
    msg.summary.tags = tags.iter().map(|value| TagId::from(*value)).collect();
}

fn list_id(msg: &mut MessageDetail, value: &str) {
    msg.headers
        .push(("List-Id".to_owned(), value.to_owned()));
}

pub fn work_folder(kind: &str) -> FolderId {
    FolderId::from(format!("{WORK_ACCOUNT}-{kind}"))
}

fn seeded_messages() -> Vec<MessageDetail> {
    let mut fastmail = message(
        "m-fastmail-invoice",
        WORK_ACCOUNT,
        email(Some("Fastmail Billing"), "billing@fastmail.com"),
        "Your Fastmail invoice",
        "Invoice for December",
    );
    place(&mut fastmail, "inbox");

    let mut arch = message(
        "m-arch-security",
        WORK_ACCOUNT,
        email(Some("Arch Security"), "security@archlinux.org"),
        "[arch-security] Advisory",
        "Security update available",
    );
    place(&mut arch, "inbox");
    label(&mut arch, &["tag-security", "tag-important"]);

    let mut github = message(
        "m-github-notch",
        WORK_ACCOUNT,
        email(Some("GitHub"), "notifications@github.com"),
        "Review requested",
        "Please review the pull request",
    );
    place(&mut github, "inbox");

    let mut wg_notes = message(
        "m-rust-wg-notes",
        WORK_ACCOUNT,
        email(Some("Rust Mail WG"), "wg@rust-mail.dev"),
        "[rust-mail-wg] Notes",
        "Meeting notes",
    );
    place(&mut wg_notes, "inbox");
    list_id(&mut wg_notes, "rust-mail-wg.lists.rust-mail.dev");

    let mut zhou = message(
        "m-zhou-exhibition",
        WORK_ACCOUNT,
        email(Some("Zhou"), "zhou@example.org"),
        "Exhibition",
        "See you there",
    );
    place(&mut zhou, "inbox");

    let mut wg_agenda = message(
        "m-rust-wg-agenda",
        WORK_ACCOUNT,
        email(Some("Rust Mail WG"), "wg@rust-mail.dev"),
        "[rust-mail-wg] Agenda",
        "Agenda for December",
    );
    place(&mut wg_agenda, "archive");
    list_id(&mut wg_agenda, "rust-mail-wg.lists.rust-mail.dev");

    let mut receipt = message(
        "m-sent-receipt",
        WORK_ACCOUNT,
        email(None, "shop@example.net"),
        "Receipt",
        "Thanks for your order",
    );
    place(&mut receipt, "sent");

    let mut spam = message(
        "m-trash-spam",
        WORK_ACCOUNT,
        email(None, "spam@example.net"),
        "Spam",
        "Buy now",
    );
    place(&mut spam, "trash");

    vec![
        fastmail, arch, github, wg_notes, zhou, wg_agenda, receipt, spam,
    ]
}

fn seeded_rules() -> Vec<FilterRule> {
    vec![
        with_hits(
            rule(
                "rule-fastmail-billing",
                vec![cond(ConditionField::From, ConditionOp::Contains, "fastmail")],
                vec![
                    FilterAction::AddTag(tag("tag-billing")),
                    FilterAction::MoveToFolder(work_folder("archive")),
                ],
            ),
            12,
        ),
        with_hits(
            rule(
                "rule-github-notch",
                vec![cond(ConditionField::From, ConditionOp::Contains, "github")],
                vec![
                    FilterAction::AddTag(tag("tag-oss")),
                    FilterAction::Star,
                ],
            ),
            18,
        ),
        with_hits(
            rule(
                "rule-arch-security",
                vec![cond(ConditionField::From, ConditionOp::Contains, "archlinux")],
                vec![
                    FilterAction::AddTag(tag("tag-security")),
                    FilterAction::AddTag(tag("tag-important")),
                    FilterAction::Star,
                ],
            ),
            7,
        ),
        with_hits(
            rule(
                "rule-rust-mail-wg",
                vec![cond(
                    ConditionField::HeaderListId,
                    ConditionOp::Equals,
                    "rust-mail-wg",
                )],
                vec![
                    FilterAction::AddTag(tag("tag-oss")),
                    FilterAction::MoveToFolder(work_folder("archive")),
                ],
            ),
            31,
        ),
    ]
}

pub fn seeded_store() -> MailStore {
    let store = MailStore::open_in_memory().expect("open in-memory store");
    let account_id = AccountId::from(WORK_ACCOUNT);
    store
        .upsert_account(&Account {
            id: account_id.clone(),
            display_name: "Work".to_owned(),
            email: "work@example.org".to_owned(),
            protocol: ProtocolKind::LocalOnly,
            signature: String::new(),
            server: None,
        })
        .expect("upsert account");
    store
        .ensure_default_folders(&account_id)
        .expect("ensure default folders");
    for (id, name, color) in TAGS {
        let tag = Tag::new(id, name, color).expect("valid tag");
        store.upsert_tag(&tag).expect("upsert tag");
    }
    for msg in seeded_messages() {
        store.upsert_message(&msg).expect("upsert message");
    }
    for rule in seeded_rules() {
        store.upsert_rule(&rule).expect("upsert rule");
    }
    store
}

pub fn tag(value: &str) -> TagId {
    TagId::from(value)
}

pub fn folder(value: &str) -> FolderId {
    FolderId::from(value)
}
