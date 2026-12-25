//! Static sample inbox shown beside the welcome copy; never reads user mail.

#[path = "mock/list.rs"]
mod list;
#[path = "mock/reader.rs"]
mod reader;

use rune::{Color, El, GridTrack, Icon, Shadow, TextStyle, col, el, icon, row, text};

use crate::theme::ThemePalette;
use crate::theme::icons;

const FOLDERS: [(&Icon, &str, Option<&str>); 5] = [
    (&icons::INBOX, "统一收件箱", Some("4")),
    (&icons::STAR, "星标", None),
    (&icons::FILE_TEXT, "草稿", None),
    (&icons::SEND, "已发送", None),
    (&icons::ARCHIVE, "归档", None),
];

pub(super) fn window(p: &ThemePalette) -> El {
    el()
        .key("onboarding-welcome-window")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .fill(p.reading)
        .border_sides([1.0, 0.0, 0.0, 1.0], p.border_strong)
        .clip_corners([10.0, 0.0, 0.0, 0.0])
        .box_shadow(Shadow {
            x: -8.0,
            y: 8.0,
            blur: 28.0,
            spread: 0.0,
            color: p.shadow.alpha(0.08),
            inset: false,
        })
        .grid_columns(&[
            GridTrack::fixed(164.0),
            GridTrack::fixed(236.0),
            GridTrack::new(0.0, 1.0),
        ])
        .grid_rows(&[GridTrack::new(0.0, 1.0)])
        .child(side(p))
        .child(list::list(p, 4))
        .child(reader::reader(p, false))
}

pub(super) fn mobile_window(p: &ThemePalette) -> El {
    el()
        .key("onboarding-welcome-window")
        .w_full()
        .h(250.0)
        .shrink()
        .fill(p.reading)
        .border(1.0, p.border)
        .clip_rounded(10.0)
        .grid_columns(&[GridTrack::fixed(138.0), GridTrack::new(0.0, 1.0)])
        .grid_rows(&[GridTrack::new(0.0, 1.0)])
        .child(list::list(p, 3))
        .child(reader::reader(p, true))
}

fn side(p: &ThemePalette) -> El {
    col()
        .key("onboarding-welcome-window-side")
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .fill(p.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.border)
        .px(10.0)
        .py(16.0)
        .gap(3.0)
        .children(
            FOLDERS
                .iter()
                .enumerate()
                .map(|(index, &(glyph, label, count))| side_item(index, glyph, label, count, p)),
        )
}

fn side_item(
    index: usize,
    glyph: &'static Icon,
    label: &'static str,
    count: Option<&'static str>,
    p: &ThemePalette,
) -> El {
    let active = index == 0;
    let mut item = row()
        .key(format!("onboarding-welcome-folder-{index}"))
        .w_full()
        .h(29.0)
        .shrink()
        .items_center()
        .gap(8.0)
        .px(9.0)
        .radius(6.0)
        .fill(if active {
            p.selected
        } else {
            Color::TRANSPARENT
        })
        .child(icon(glyph, 13.0).color(if active {
            p.accent
        } else {
            p.text_muted
        }))
        .child(
            text(label)
                .font(TextStyle::new(12.0, if active { 600.0 } else { 400.0 }))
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
                .font(TextStyle::new(11.0, 500.0))
                .color(if active { p.accent } else { p.text_muted }),
        );
    }
    item
}
