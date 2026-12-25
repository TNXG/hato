//! Non-interactive sample inbox preview shared by onboarding and settings.
//!
//! The preview never reads user messages: it renders a fixed fictional inbox tinted with the
//! active palette and switches geometry with the chosen density and desktop layout.

mod reader;
mod sample;

use hato_domain::{Density, DesktopLayout};
use rune::{Color, El, TextStyle, col, el, row, text};

use self::reader::sample_reader;
use self::sample::{SAMPLES, Sample, sample_side};
use crate::model::AppState;
use crate::theme::ThemePalette;

pub(super) fn preview(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let compact = state.settings.density == Density::Compact;
    let height = if mobile { 215.0 } else { 320.0 };
    let mut body = row()
        .key("appearance-preview-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0);
    if !mobile {
        body = body.child(sample_side(compact, p));
    }
    let rows = match (mobile, compact) {
        (true, true) => 4,
        (true, false) => 3,
        (false, true) => 5,
        (false, false) => 4,
    };
    body = match state.settings.layout {
        DesktopLayout::ThreePane => body
            .child(sample_list(compact, mobile, rows, p))
            .child(sample_reader(compact, mobile, false, p)),
        DesktopLayout::HorizontalTable => body.child(
            col()
                .key("appearance-preview-table-workspace")
                .grow(1.0)
                .h_full()
                .min_w(0.0)
                .min_h(0.0)
                .child(sample_table(compact, mobile, p))
                .child(
                    sample_reader(compact, mobile, true, p)
                        .w_full()
                        .h(if mobile { 84.0 } else { 134.0 })
                        .shrink(),
                ),
        ),
    };
    col()
        .key("appearance-preview")
        .role("img")
        .label("Hato 界面实时预览")
        .w_full()
        .h(height)
        .shrink()
        .radius(10.0)
        .fill(p.sidebar)
        .border(1.0, p.border)
        .clip_rounded(10.0)
        .child(preview_bar(p))
        .child(body)
}

fn preview_bar(p: &ThemePalette) -> El {
    row()
        .key("appearance-preview-bar")
        .w_full()
        .h(26.0)
        .shrink()
        .items_center()
        .gap(6.0)
        .px(10.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
        .child(
            row()
                .gap(5.0)
                .items_center()
                .children((0..3).map(|_| {
                    el()
                        .size(7.0, 7.0)
                        .radius(3.5)
                        .fill(p.border_strong)
                })),
        )
        .child(
            text("Hato — 统一收件箱")
                .font(TextStyle::new(11.0, 400.0))
                .color(p.text_muted)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
}

fn sample_list(compact: bool, mobile: bool, rows: usize, p: &ThemePalette) -> El {
    let head_h = if mobile { 24.0 } else { 28.0 };
    let mut list = col()
        .key("appearance-preview-list")
        .h_full()
        .min_w(0.0)
        .fill(p.list)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.divider)
        .child(
            row()
                .key("appearance-preview-list-header")
                .w_full()
                .h(head_h)
                .shrink()
                .items_center()
                .justify_between()
                .px(if mobile { 8.0 } else { 12.0 })
                .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
                .child(
                    text("统一收件箱")
                        .font(TextStyle::new(if mobile { 11.0 } else { 12.0 }, 600.0))
                        .color(p.text_primary)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text("3")
                        .font(TextStyle::new(10.5, 500.0))
                        .color(p.accent),
                ),
        );
    list = if mobile {
        list.w_frac(0.46)
    } else {
        list.w_frac(0.32)
    };
    list.children(
        SAMPLES
            .iter()
            .take(rows)
            .enumerate()
            .map(|(index, sample)| sample_row(index, sample, index == 0, compact, mobile, p)),
    )
}

fn sample_table(compact: bool, mobile: bool, p: &ThemePalette) -> El {
    let font = TextStyle::new(if mobile { 9.0 } else { 10.5 }, 400.0);
    let cell = |label: &'static str, fraction: f32, ink: Color| {
        text(label)
            .font(font)
            .color(ink)
            .w_frac(fraction)
            .min_w(0.0)
            .truncate()
    };
    let header = row()
        .key("appearance-preview-table-header")
        .w_full()
        .h(if compact { 20.0 } else { 24.0 })
        .shrink()
        .items_center()
        .px(8.0)
        .fill(p.sidebar)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
        .child(cell("发件人", 0.25, p.text_muted))
        .child(cell("主题", 0.59, p.text_muted))
        .child(cell("时间", 0.16, p.text_muted));
    col()
        .key("appearance-preview-table")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(p.list)
        .clip_rounded(0.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(header)
        .children(SAMPLES.iter().take(if mobile { 3 } else { 4 }).enumerate().map(|(index, sample)| {
            row()
                .key(format!("appearance-preview-table-row-{index}"))
                .w_full()
                .h(if compact { 21.0 } else { 27.0 })
                .shrink()
                .items_center()
                .px(8.0)
                .fill(if index == 0 { p.selected } else { Color::TRANSPARENT })
                .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
                .child(cell(sample.sender, 0.25, p.text_primary))
                .child(cell(sample.subject, 0.59, p.text_primary))
                .child(cell(sample.time, 0.16, p.text_muted))
        }))
}

fn sample_row(
    index: usize,
    sample: &Sample,
    selected: bool,
    compact: bool,
    mobile: bool,
    p: &ThemePalette,
) -> El {
    let weight = if sample.unread { 600.0 } else { 400.0 };
    let ink = if sample.unread {
        p.text_primary
    } else {
        p.text_secondary
    };
    let dot = if sample.unread {
        el()
            .size(5.0, 5.0)
            .shrink()
            .radius(if compact { 1.0 } else { 2.5 })
            .fill(p.unread_dot)
    } else {
        el().size(5.0, 5.0).shrink().fill(Color::TRANSPARENT)
    };
    let mut content = col()
        .key(format!("appearance-preview-row-{index}"))
        .grow(1.0)
        .min_w(0.0)
        .gap(if compact || mobile { 1.0 } else { 2.0 })
        .px(if compact { 9.0 } else { 12.0 })
        .py(if mobile || compact { 6.0 } else { 8.0 })
        .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(5.0)
                .child(dot)
                .child(
                    text(sample.sender)
                        .font(TextStyle::new(if mobile { 10.5 } else { 11.5 }, weight))
                        .color(ink)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(sample.time)
                        .font(TextStyle::new(10.0, 400.0))
                        .color(p.text_muted),
                ),
        )
        .child(
            text(sample.subject)
                .font(TextStyle::new(if mobile { 10.5 } else { 11.5 }, weight))
                .color(ink)
                .truncate()
                .w_full(),
        );
    if !compact {
        content = content.child(
            text(sample.snippet)
                .key(format!("appearance-preview-snippet-{index}"))
                .font(TextStyle::new(10.5, 400.0))
                .color(p.text_muted)
                .truncate()
                .w_full(),
        );
    }
    let marker = if selected {
        p.accent
    } else {
        Color::TRANSPARENT
    };
    row()
        .key(format!("appearance-preview-item-{index}"))
        .w_full()
        .shrink()
        .fill(if selected {
            p.selected
        } else {
            Color::TRANSPARENT
        })
        .child(el().w(2.0).fill(marker))
        .child(content)
}
