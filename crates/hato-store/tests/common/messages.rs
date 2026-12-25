#![forbid(unsafe_code)]
#![allow(dead_code)]

use hato_domain::{MessageDetail, PgpStatus};

use super::builder::MessageBuilder;

const ACC_PERSONAL: &str = "acc-personal";
const ACC_WORK: &str = "acc-work";
const FOLDER_INBOX: &str = "inbox";
const FOLDER_ARCHIVE: &str = "archive";
const FOLDER_SENT: &str = "sent";

/// Build all fixture messages. Order does not matter; lists sort by timestamp.
pub(crate) fn fixture_messages() -> Vec<MessageDetail> {
    vec![
        github_prs(),
        fastmail_invoice(),
        arch_security(),
        zhou_exhibition(),
        rust_wg_agenda(),
        rust_wg_notes(),
        sent_rust_wg_reply(),
        zhou_ticket_archived(),
    ]
}

fn github_prs() -> MessageDetail {
    MessageBuilder::new("m-github-prs", "t-github-prs", ACC_WORK, FOLDER_INBOX)
        .from(Some("GitHub Notifications"), "notifications@github.com")
        .to(Some("林知夏"), "zhixia@rust-mail.dev")
        .subject("[hato] 3 pull requests need your review")
        .snippet("Review requested on #482 GPU text shaping, #479 IMAP IDLE reconnect, and #475 FTS5 trigram search.")
        .time(1_798_165_440, "10:24")
        .size(8_432)
        .tag("tag-oss")
        .header("Message-ID", "<hato-pr-482@github.com>")
        .header("List-Id", "hato.hato.github.com")
        .body("林知夏，你好：\n\n以下 pull request 正在等待你的审阅：\n- #482 GPU 文本整形管线（rune）\n- #479 IMAP IDLE 断线重连退避\n- #475 FTS5 trigram 全文检索\n\n请在本周内给出反馈。\n— GitHub Notifications")
        .html("<p>林知夏，你好：</p><p>3 个 pull request 等待审阅：<strong>#482</strong>、<strong>#479</strong>、<strong>#475</strong>。</p><img src=\"https://github.com/pixel.png\" alt=\"tracking\">")
        .blocked_images(1)
        .build()
}

fn fastmail_invoice() -> MessageDetail {
    MessageBuilder::new(
        "m-fastmail-invoice",
        "t-fastmail-invoice",
        ACC_PERSONAL,
        FOLDER_INBOX,
    )
    .from(Some("Fastmail Billing"), "billing@fastmail.com")
    .to(Some("林知夏"), "lin.zhixia@fastmail.com")
    .subject("Your Fastmail invoice for December 2026")
    .snippet("Invoice #FM-2026-1218 for ¥128.00 is ready. Your plan renews on January 1, 2027.")
    .time(1_798_161_120, "09:12")
    .size(48_210)
    .tag("tag-billing")
    .attachment(
        "att-invoice",
        "invoice-2026-12.pdf",
        "application/pdf",
        48_210,
    )
    .header("Message-ID", "<invoice-2026-12@fastmail.com>")
    .body("Hi 林知夏,\n\nYour Fastmail invoice #FM-2026-1218 is attached.\nAmount due: ¥128.00 CNY\nRenewal date: January 1, 2027\n\nThank you for using Fastmail.\nFastmail Billing")
    .build()
}

fn arch_security() -> MessageDetail {
    MessageBuilder::new(
        "m-arch-security",
        "t-arch-security",
        ACC_WORK,
        FOLDER_INBOX,
    )
    .from(
        Some("Arch Linux Security"),
        "arch-security@lists.archlinux.org",
    )
    .to(Some("林知夏"), "zhixia@rust-mail.dev")
    .subject("[ASA-202612-01] Critical: openssl 3.5.0-1 security update")
    .snippet("CVE-2026-42117: a critical flaw in OpenSSL 3.5 allows remote code execution via a malformed TLS ClientHello.")
    .time(1_798_126_800, "昨天")
    .size(15_240)
    .tag("tag-security")
    .tag("tag-important")
    .signed("C7E2 9A4B 1F3D 88A0")
    .header("Message-ID", "<asa-202612-01@archlinux.org>")
    .header("List-Id", "arch-security.lists.archlinux.org")
    .body("Arch Linux Security Advisory ASA-202612-01\n\nPackage: openssl 3.5.0-1\nSeverity: Critical (CVE-2026-42117)\n\nA malformed TLS ClientHello can trigger remote code execution. Upgraded packages are available in core.\n\n请尽快在构建机上执行 pacman -Syu 并重启依赖 TLS 的服务。\n— Arch Linux Security Team")
    .build()
}

fn zhou_exhibition() -> MessageDetail {
    MessageBuilder::new(
        "m-zhou-exhibition",
        "t-zhou-exhibition",
        ACC_PERSONAL,
        FOLDER_INBOX,
    )
    .from(Some("周明轩"), "mingxuan.zhou@example.com")
    .to(Some("林知夏"), "lin.zhixia@fastmail.com")
    .subject("周末一起去看展吗？")
    .snippet("知夏，周六下午上海博物馆有个宋代书画特展，我多拿了一张票，要不要一起去？")
    .time(1_798_110_300, "昨天")
    .size(6_210)
    .starred()
    .tag("tag-reply")
    .header("Message-ID", "<exhibition-20261224@example.com>")
    .body("知夏：\n\n周六下午上海博物馆有个宋代书画特展，我多拿了一张票。两点在博物馆东门碰面，看完可以顺路去喝杯咖啡。\n\n你有空吗？\n明轩")
    .build()
}

fn rust_wg_agenda() -> MessageDetail {
    MessageBuilder::new(
        "m-rust-wg-agenda",
        "t-rust-mail-wg",
        ACC_WORK,
        FOLDER_ARCHIVE,
    )
    .from(Some("Rust Mail WG"), "wg@rust-mail.dev")
    .to(Some("林知夏"), "zhixia@rust-mail.dev")
    .subject("[rust-mail-wg] Agenda for December")
    .snippet("十二月议程：QRESYNC 增量同步、IDLE 重连策略、RFC 评审排期。")
    .time(1_797_772_800, "12月20日")
    .size(9_120)
    .read()
    .thread_count(3)
    .tag("tag-oss")
    .signed("9F3A 22C1 7B44 D0E9")
    .header("Message-ID", "<wg-agenda-202612@rust-mail.dev>")
    .header("List-Id", "rust-mail-wg.lists.rust-mail.dev")
    .body("各位：\n\n十二月工作组议程如下：\n1. QRESYNC 增量同步落地\n2. IDLE 断线重连退避\n3. RFC 评审排期\n\n林知夏，请提前准备 store 层 FTS5 的说明。\n— Rust Mail WG")
    .build()
}

fn rust_wg_notes() -> MessageDetail {
    MessageBuilder::new(
        "m-rust-wg-notes",
        "t-rust-mail-wg",
        ACC_WORK,
        FOLDER_INBOX,
    )
    .from(Some("Rust Mail WG"), "wg@rust-mail.dev")
    .to(Some("林知夏"), "zhixia@rust-mail.dev")
    .subject("[rust-mail-wg] Meeting notes: IMAP QRESYNC + IDLE")
    .snippet("会议纪要：QRESYNC 增量同步方案、IDLE 断线重连退避，以及十二月 RFC 评审排期。")
    .time(1_798_013_700, "08:15")
    .size(23_140)
    .read()
    .starred()
    .thread_count(3)
    .tag("tag-oss")
    .tag("tag-work")
    .signed("9F3A 22C1 7B44 D0E9")
    .attachment(
        "att-wg-notes",
        "wg-notes-2026-12.pdf",
        "application/pdf",
        23_140,
    )
    .header("Message-ID", "<wg-notes-20261223@rust-mail.dev>")
    .header("List-Id", "rust-mail-wg.lists.rust-mail.dev")
    .quoted(1, "> 上周结论：QRESYNC 优先于 CONDSTORE 落地。")
    .body("会议纪要（2026-12-23）\n\nQRESYNC：增量同步以 uid_validity + highest_modseq 作为游标，失败时回退全量。\nIDLE：断线后指数退避重连，上限 60 秒。\nRFC：评审排期顺延至一月初。\n\n详细记录见附件。\n— Rust Mail WG")
    .build()
}

fn sent_rust_wg_reply() -> MessageDetail {
    MessageBuilder::new(
        "m-sent-rust-wg-reply",
        "t-rust-mail-wg",
        ACC_WORK,
        FOLDER_SENT,
    )
    .from(Some("林知夏"), "zhixia@rust-mail.dev")
    .to(Some("Rust Mail WG"), "wg@rust-mail.dev")
    .subject("Re: [rust-mail-wg] Meeting notes: IMAP QRESYNC + IDLE")
    .snippet("收到纪要。store 侧 FTS5 trigram 索引已经验证，QRESYNC 游标字段与本地表结构对齐。")
    .time(1_798_018_200, "09:30")
    .size(7_480)
    .read()
    .thread_count(3)
    .tag("tag-oss")
    .signed("9F3A 22C1 7B44 D0E9")
    .header("Message-ID", "<wg-reply-20261223@rust-mail.dev>")
    .header("In-Reply-To", "<wg-notes-20261223@rust-mail.dev>")
    .body("WG 好：\n\n收到纪要。store 侧 FTS5 trigram 索引已经验证，QRESYNC 游标字段与本地表结构对齐。我会在 RFC 评审前补上迁移测试。\n\n林知夏\nRust Mail WG")
    .build()
}

fn zhou_ticket_archived() -> MessageDetail {
    MessageBuilder::new(
        "m-zhou-ticket",
        "t-zhou-ticket",
        ACC_PERSONAL,
        FOLDER_ARCHIVE,
    )
    .from(Some("周明轩"), "mingxuan.zhou@example.com")
    .to(Some("林知夏"), "lin.zhixia@fastmail.com")
    .subject("Re: 展览门票已订好")
    .snippet("票订好了，周六下午两点在博物馆东门碰面。")
    .time(1_797_576_600, "12月18日")
    .size(4_980)
    .read()
    .pgp(PgpStatus::Unverified)
    .header("Message-ID", "<ticket-20261218@example.com>")
    .body("知夏：\n\n票订好了，周六下午两点在博物馆东门碰面。记得带上身份证。\n\n明轩")
    .build()
}
