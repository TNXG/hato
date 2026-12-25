//! Fixed fictional inbox fixtures shared by offscreen inbox and appearance scenes.

use hato_domain::{
    Account, AccountId, Density, EmailAddress, FolderId, MessageDetail, MessageId, MessageSummary,
    PgpStatus, ProtocolKind, ThemeMode, ThreadId,
};
use hato_ui::AppState;

use crate::controller::HatoController;

const ACCOUNT_ID: &str = "acc-lin-zhixia-fastmail-com";
const ACCOUNT_EMAIL: &str = "lin.zhixia@fastmail.com";

struct Sample {
    sender: &'static str,
    address: &'static str,
    time: &'static str,
    epoch: i64,
    subject: &'static str,
    snippet: &'static str,
    body: &'static str,
    unread: bool,
    starred: bool,
}

const SAMPLES: [Sample; 5] = [
    Sample {
        sender: "林知夏",
        address: "zhixia@studio.jp",
        time: "10:42",
        epoch: 1_766_530_920,
        subject: "周五的发布清单已更新",
        snippet: "把桌面与移动端的图标都核对了一遍…",
        body: "把桌面与移动端的测试清单都过了一遍，浅色和暗色下的对比度已经对齐。\n\n附件是整理好的最终清单，确认后就可以进入发布流程。",
        unread: true,
        starred: false,
    },
    Sample {
        sender: "GitHub",
        address: "notifications@github.com",
        time: "09:18",
        epoch: 1_766_525_880,
        subject: "[hato] feat: support IMAP IDLE",
        snippet: "Merged into main — reduces wakeups.",
        body: "The IMAP IDLE change is merged into main.\n\nIt keeps one idle connection per mailbox and reduces polling wakeups.",
        unread: true,
        starred: true,
    },
    Sample {
        sender: "Fastmail",
        address: "receipts@fastmail.com",
        time: "昨天",
        epoch: 1_766_500_000,
        subject: "Annual plan receipt",
        snippet: "Thank you for renewing your account.",
        body: "Thank you for renewing your annual plan.\n\nThis receipt is a fictional sample message for the Hato preview.",
        unread: false,
        starred: false,
    },
    Sample {
        sender: "周明轩",
        address: "mingxuan@studio.jp",
        time: "12/23",
        epoch: 1_766_410_000,
        subject: "下周碰一下快捷键方案",
        snippet: "整理了一版 j/k 列表导航对照表。",
        body: "整理了一版 j/k 列表导航对照表，下周一碰一下取舍。\n\n重点看看归档、星标和跳转未读的按键顺序。",
        unread: false,
        starred: false,
    },
    Sample {
        sender: "Rust Mail WG",
        address: "wg@mail.example.org",
        time: "12/21",
        epoch: 1_766_240_000,
        subject: "MIME streaming decoder notes",
        snippet: "Notes from the December sync call.",
        body: "Notes from the December sync call.\n\nThe group agreed to stream MIME bodies instead of buffering whole messages.",
        unread: false,
        starred: false,
    },
];

/// Hydrate an in-memory inbox with the fixed fictional account and sample messages.
pub(super) fn inbox_state(theme: ThemeMode, density: Density) -> AppState {
    let controller = HatoController::open_in_memory().expect("open in-memory mail store");
    let mut settings = controller.store().load_settings().expect("load settings");
    settings.theme = theme;
    settings.density = density;
    controller.store().save_settings(&settings).expect("save settings");
    install_sample_inbox(&controller);
    controller.hydrate().expect("hydrate sample inbox")
}

fn install_sample_inbox(controller: &HatoController) {
    let account = Account {
        id: AccountId::new(ACCOUNT_ID),
        display_name: "林知夏".to_owned(),
        email: ACCOUNT_EMAIL.to_owned(),
        protocol: ProtocolKind::LocalOnly,
        signature: String::new(),
        server: None,
    };
    controller.store().upsert_account(&account).expect("insert sample account");
    controller
        .store()
        .ensure_default_folders(&account.id)
        .expect("create sample folders");
    let inbox = FolderId::new(format!("{ACCOUNT_ID}-inbox"));
    for (index, sample) in SAMPLES.iter().enumerate() {
        let detail = detail_for(&account.id, &inbox, index, sample);
        controller.store().upsert_message(&detail).expect("insert sample message");
    }
}

fn detail_for(
    account_id: &AccountId,
    inbox: &FolderId,
    index: usize,
    sample: &Sample,
) -> MessageDetail {
    let id = format!("sample-{}", index + 1);
    let summary = MessageSummary {
        id: MessageId::new(id.clone()),
        thread_id: ThreadId::new(format!("thread-{id}")),
        account_id: account_id.clone(),
        folder_id: inbox.clone(),
        from: EmailAddress::new(Some(sample.sender), sample.address),
        to: vec![EmailAddress::new(None, ACCOUNT_EMAIL)],
        cc: Vec::new(),
        subject: sample.subject.to_owned(),
        snippet: sample.snippet.to_owned(),
        sent_at_epoch: sample.epoch,
        display_time: sample.time.to_owned(),
        size_bytes: 2_400 + index as u64 * 640,
        is_read: !sample.unread,
        is_starred: sample.starred,
        has_attachments: false,
        thread_count: 1,
        tags: Vec::new(),
        pgp: PgpStatus::None,
    };
    MessageDetail {
        summary,
        body_text: sample.body.to_owned(),
        body_html: None,
        headers: vec![("Subject".to_owned(), sample.subject.to_owned())],
        attachments: Vec::new(),
        blocked_remote_images: 0,
        quoted_history_count: 0,
        quoted_preview: None,
    }
}
