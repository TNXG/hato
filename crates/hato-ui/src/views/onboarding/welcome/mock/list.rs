//! Sample message list pane inside the welcome inbox mock.

use rune::{Color, El, TextStyle, col, el, row, text};

use crate::theme::ThemePalette;

struct Mail {
    sender: &'static str,
    time: &'static str,
    subject: &'static str,
    snippet: &'static str,
    unread: bool,
}

const MAIL: [Mail; 4] = [
    Mail {
        sender: "林知夏",
        time: "10:42",
        subject: "周五的发布清单已更新",
        snippet: "把桌面与移动端的图标都核对了一遍…",
        unread: true,
    },
    Mail {
        sender: "GitHub",
        time: "09:18",
        subject: "[hato] feat: support IMAP IDLE",
        snippet: "Merged into main — reduces wakeups…",
        unread: true,
    },
    Mail {
        sender: "Fastmail",
        time: "昨天",
        subject: "Annual plan receipt",
        snippet: "Thank you for renewing your account.",
        unread: false,
    },
    Mail {
        sender: "周明轩",
        time: "12/23",
        subject: "下周碰一下快捷键方案",
        snippet: "整理了一版 j/k 列表导航对照表。",
        unread: false,
    },
];

pub(super) fn list(p: &ThemePalette, visible_rows: usize) -> El {
    col()
        .key("onboarding-welcome-window-list")
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .fill(p.list)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.border)
        .child(list_header(p))
        .children(
            MAIL.iter()
                .take(visible_rows)
                .enumerate()
                .map(|(index, mail)| mail_row(index, mail, p)),
        )
}

fn list_header(p: &ThemePalette) -> El {
    row()
        .key("onboarding-welcome-list-header")
        .w_full()
        .shrink()
        .items_center()
        .justify_between()
        .px(14.0)
        .pt(14.0)
        .pb(10.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(
            text("统一收件箱")
                .font(TextStyle::new(13.0, 600.0))
                .color(p.text_primary),
        )
        .child(
            text("4")
                .font(TextStyle::new(11.0, 500.0))
                .color(p.accent),
        )
}

fn mail_row(index: usize, mail: &Mail, p: &ThemePalette) -> El {
    let selected = index == 0;
    let weight = if mail.unread { 600.0 } else { 400.0 };
    let ink = if mail.unread {
        p.text_primary
    } else {
        p.text_secondary
    };
    let dot = if mail.unread {
        el().size(5.0, 5.0).shrink().radius(2.5).fill(p.unread_dot)
    } else {
        el().size(5.0, 5.0).shrink().fill(Color::TRANSPARENT)
    };
    row()
        .key(format!("onboarding-welcome-mail-{index}"))
        .w_full()
        .shrink()
        .fill(if selected {
            p.selected
        } else {
            Color::TRANSPARENT
        })
        .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
        .child(el().w(2.0).shrink().fill(if selected {
            p.accent
        } else {
            Color::TRANSPARENT
        }))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .px(14.0)
                .py(12.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(5.0)
                        .child(dot)
                        .child(
                            text(mail.sender)
                                .font(TextStyle::new(12.0, weight))
                                .color(ink)
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            text(mail.time)
                                .font(TextStyle::new(10.5, 400.0))
                                .color(p.text_muted),
                        ),
                )
                .child(
                    text(mail.subject)
                        .font(TextStyle::new(12.0, weight))
                        .color(ink)
                        .truncate()
                        .w_full(),
                )
                .child(
                    text(mail.snippet)
                        .font(TextStyle::new(11.0, 400.0))
                        .color(p.text_muted)
                        .truncate()
                        .w_full(),
                ),
        )
}
