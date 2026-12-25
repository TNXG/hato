//! Fictional inbox fixtures and the preview's miniature folder rail.

use rune::{Color, El, TextStyle, col, icon, row, text};

use crate::theme::ThemePalette;
use crate::theme::icons;

pub(super) struct Sample {
    pub(super) sender: &'static str,
    pub(super) time: &'static str,
    pub(super) subject: &'static str,
    pub(super) snippet: &'static str,
    pub(super) unread: bool,
}

pub(super) const SAMPLES: [Sample; 5] = [
    Sample {
        sender: "林知夏",
        time: "10:42",
        subject: "周五的发布清单已更新",
        snippet: "把桌面与移动端的图标都核对了一遍…",
        unread: true,
    },
    Sample {
        sender: "GitHub",
        time: "09:18",
        subject: "[hato] feat: support IMAP IDLE",
        snippet: "Merged into main — reduces wakeups.",
        unread: true,
    },
    Sample {
        sender: "Fastmail",
        time: "昨天",
        subject: "Annual plan receipt",
        snippet: "Thank you for renewing your account.",
        unread: false,
    },
    Sample {
        sender: "周明轩",
        time: "12/23",
        subject: "下周碰一下快捷键方案",
        snippet: "整理了一版 j/k 列表导航对照表。",
        unread: false,
    },
    Sample {
        sender: "Rust Mail WG",
        time: "12/21",
        subject: "MIME streaming decoder notes",
        snippet: "Notes from the December sync call.",
        unread: false,
    },
];

pub(super) fn sample_side(compact: bool, p: &ThemePalette) -> El {
    let items: [(&rune::Icon, &str, Option<&str>); 5] = [
        (&icons::INBOX, "收件箱", Some("3")),
        (&icons::STAR, "星标", None),
        (&icons::FILE_TEXT, "草稿", None),
        (&icons::SEND, "已发送", None),
        (&icons::ARCHIVE, "归档", None),
    ];
    col()
        .key("appearance-preview-side")
        .w_frac(0.20)
        .h_full()
        .min_w(0.0)
        .fill(p.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.border)
        .gap(2.0)
        .padding(if compact { 6.0 } else { 8.0 })
        .children(
            items
                .iter()
                .enumerate()
                .map(|(index, &(glyph, label, count))| {
                    nav_item(index, glyph, label, count, compact, p)
                }),
        )
}

fn nav_item(
    index: usize,
    glyph: &'static rune::Icon,
    label: &str,
    count: Option<&str>,
    compact: bool,
    p: &ThemePalette,
) -> El {
    let active = index == 0;
    let mut item = row()
        .key(format!("appearance-preview-nav-{index}"))
        .w_full()
        .h(if compact { 23.0 } else { 26.0 })
        .items_center()
        .gap(6.0)
        .px(7.0)
        .radius(5.0)
        .fill(if active {
            p.selected
        } else {
            Color::TRANSPARENT
        })
        .child(icon(glyph, 12.0).color(if active {
            p.accent
        } else {
            p.text_muted
        }))
        .child(
            text(label.to_owned())
                .font(TextStyle::new(
                    if compact { 10.5 } else { 11.5 },
                    if active { 600.0 } else { 400.0 },
                ))
                .color(if active {
                    p.text_primary
                } else {
                    p.text_secondary
                })
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );
    if let Some(count) = count {
        item = item.child(
            text(count)
                .font(TextStyle::new(10.0, 500.0))
                .color(if active {
                    p.accent
                } else {
                    p.text_muted
                }),
        );
    }
    item
}
