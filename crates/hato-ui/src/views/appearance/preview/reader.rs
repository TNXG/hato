//! Miniature reading pane inside the live preview.

use rune::{El, TextStyle, col, el, icon, row, text};

use crate::theme::ThemePalette;
use crate::theme::icons;

pub(super) fn sample_reader(compact: bool, mobile: bool, stacked: bool, p: &ThemePalette) -> El {
    let mut reader = col()
        .key("appearance-preview-reader")
        .h_full()
        .min_w(0.0)
        .fill(p.reading);
    reader = if mobile {
        reader.grow(1.0)
    } else {
        reader.w_frac(0.48)
    };
    reader
        .child(reader_bar(compact, mobile, p))
        .child(reader_body(compact, mobile, stacked, p))
}

fn reader_bar(compact: bool, mobile: bool, p: &ThemePalette) -> El {
    let bar = row()
        .key("appearance-preview-reader-bar")
        .w_full()
        .h(if compact { 26.0 } else { 30.0 })
        .shrink()
        .items_center()
        .gap(if mobile { 6.0 } else { 10.0 })
        .px(if mobile { 8.0 } else { 12.0 })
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

fn action(glyph: &'static rune::Icon, label: &'static str, p: &ThemePalette) -> El {
    row()
        .gap(4.0)
        .items_center()
        .child(icon(glyph, 11.0).color(p.text_secondary))
        .child(
            text(label)
                .font(TextStyle::new(10.5, 400.0))
                .color(p.text_secondary),
        )
}

fn reader_body(compact: bool, mobile: bool, stacked: bool, p: &ThemePalette) -> El {
    let body_pad_x = if compact {
        16.0
    } else if mobile {
        14.0
    } else {
        20.0
    };
    let body_gap = if stacked {
        5.0
    } else if compact {
        8.0
    } else {
        10.0
    };
    let (sender, time) = if mobile {
        ("林知夏", "10:42")
    } else {
        ("林知夏 <zhixia@studio.jp>", "今天 10:42")
    };
    let body_font = TextStyle::new(if mobile { 11.0 } else { 12.0 }, 400.0);
    let body = col()
        .key("appearance-preview-reader-body")
        .w_full()
        .gap(body_gap)
        .px(body_pad_x)
        .py(if stacked {
            7.0
        } else if compact {
            12.0
        } else {
            16.0
        })
        .child(
            text("周五的发布清单已更新")
                .font(TextStyle::new(
                    if mobile {
                        12.5
                    } else if compact {
                        13.5
                    } else {
                        14.5
                    },
                    600.0,
                ))
                .color(p.text_primary)
                .truncate()
                .w_full(),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .pb(8.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
                .child(
                    text(sender)
                        .font(TextStyle::new(10.5, 400.0))
                        .color(p.text_muted)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(time)
                        .font(TextStyle::new(10.5, 400.0))
                        .color(p.text_muted),
                ),
        );
    if stacked {
        return if mobile {
            body
        } else {
            body.child(
                text("把桌面与移动端的测试清单都过了一遍，浅色与暗色的对比度已经对齐。")
                    .font(body_font)
                    .color(p.text_secondary)
                    .truncate()
                    .w_full(),
            )
        };
    }
    body.child(
            text("你好，")
                .font(body_font)
                .color(p.text_secondary),
        )
        .child(
            text(if mobile {
                "连接好邮箱后，收到的信就会出现在这里。"
            } else {
                "把桌面与移动端的测试清单都过了一遍，浅色和暗色下的对比度已经对齐。连接好你的邮箱之后，收到的信就会像这样出现在这里。"
            })
            .font(body_font)
            .color(p.text_secondary)
            .wrap()
            .w_full(),
        )
}
