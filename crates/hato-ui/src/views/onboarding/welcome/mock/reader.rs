//! Sample reading pane inside the welcome inbox mock.

use rune::{El, Icon, TextStyle, col, el, icon, row, text};

use crate::theme::ThemePalette;
use crate::theme::icons;

pub(super) fn reader(p: &ThemePalette, mobile: bool) -> El {
    let mut reader = col()
        .key("onboarding-welcome-window-reader")
        .h_full()
        .min_h(0.0)
        .fill(p.reading);
    reader = if mobile {
        reader.min_w(0.0)
    } else {
        reader.min_w(240.0)
    };
    reader
        .child(reader_bar(p, mobile))
        .child(reader_body(p, mobile))
}

fn reader_bar(p: &ThemePalette, mobile: bool) -> El {
    let bar = row()
        .key("onboarding-welcome-reader-bar")
        .w_full()
        .h(32.0)
        .shrink()
        .items_center()
        .gap(if mobile { 6.0 } else { 10.0 })
        .px(if mobile { 8.0 } else { 14.0 })
        .border_sides([0.0, 0.0, 1.0, 0.0], p.divider);
    if mobile {
        bar.child(icon(&icons::REPLY, 11.0).color(p.text_secondary))
            .child(icon(&icons::FORWARD, 11.0).color(p.text_secondary))
            .child(el().grow(1.0))
            .child(icon(&icons::ARCHIVE, 11.0).color(p.text_secondary))
            .child(icon(&icons::TRASH, 11.0).color(p.text_secondary))
    } else {
        bar.child(action(&icons::REPLY, "回复", p))
            .child(action(&icons::FORWARD, "转发", p))
            .child(el().grow(1.0))
            .child(icon(&icons::ARCHIVE, 11.0).color(p.text_secondary))
            .child(icon(&icons::TRASH, 11.0).color(p.text_secondary))
    }
}

fn action(glyph: &'static Icon, label: &'static str, p: &ThemePalette) -> El {
    row()
        .gap(4.0)
        .items_center()
        .child(icon(glyph, 11.0).color(p.text_secondary))
        .child(
            text(label)
                .font(TextStyle::new(11.0, 400.0))
                .color(p.text_secondary),
        )
}

fn reader_body(p: &ThemePalette, mobile: bool) -> El {
    let body_font = TextStyle::new(if mobile { 11.0 } else { 12.5 }, 400.0);
    col()
        .key("onboarding-welcome-reader-body")
        .w_full()
        .gap(if mobile { 6.0 } else { 10.0 })
        .px(if mobile { 12.0 } else { 22.0 })
        .py(if mobile { 12.0 } else { 18.0 })
        .child(
            text("周五的发布清单已更新")
                .font(TextStyle::new(if mobile { 13.0 } else { 15.0 }, 600.0))
                .color(p.text_primary)
                .truncate()
                .w_full(),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .pb(10.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
                .child(
                    text("林知夏 <zhixia@studio.jp>")
                        .font(TextStyle::new(11.0, 400.0))
                        .color(p.text_muted)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(if mobile { "10:42" } else { "今天 10:42" })
                        .font(TextStyle::new(11.0, 400.0))
                        .color(p.text_muted),
                ),
        )
        .child(text("你好，").font(body_font).color(p.text_secondary))
        .child(
            text(if mobile {
                "桌面和移动端的发布项都确认完了，附件是整理好的最终清单。"
            } else {
                "把桌面与移动端的测试清单都过了一遍，浅色和暗色下的对比度已经对齐。连接好你的邮箱之后，收到的信就会像这样出现在这里。"
            })
            .font(body_font)
            .color(p.text_secondary)
            .wrap()
            .w_full(),
        )
}
