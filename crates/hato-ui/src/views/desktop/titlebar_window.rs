//! Window control buttons (minimize / maximize-restore / close) for the desktop titlebar.

use rune::{Color, El, Icon, el, icon, row};

use crate::components::hover_tooltip;
use crate::model::AppState;
use crate::theme::ThemePalette;
use crate::theme::icons;

pub(super) fn window_controls(p: &ThemePalette, maximized: bool) -> El {
    let minimize = window_button(
        "window-minimize",
        &icons::MINIMIZE,
        "最小化",
        42.0,
        false,
        p,
    )
    .on_press(|_s: &mut AppState, tx: &mut rune::Tx| tx.minimize());
    let minimize = hover_tooltip(minimize, "window-minimize", "最小化", None);
    let (max_glyph, max_label) = if maximized {
        (&icons::RESTORE, "还原")
    } else {
        (&icons::MAXIMIZE, "最大化")
    };
    let maximize = window_button("window-maximize", max_glyph, max_label, 42.0, false, p)
        .on_press(|_s: &mut AppState, tx: &mut rune::Tx| tx.toggle_maximized());
    let maximize = hover_tooltip(maximize, "window-maximize", max_label, None);
    let close = window_button("window-close", &icons::X, "关闭", 44.0, true, p)
        .on_press(|_s: &mut AppState, tx: &mut rune::Tx| tx.close_window());
    let close = hover_tooltip(close, "window-close", "关闭", None);
    row()
        .key("titlebar-window-controls")
        .h_full()
        .items_center()
        .shrink()
        .child(minimize)
        .child(maximize)
        .child(close)
}

fn window_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    width: f32,
    close: bool,
    p: &ThemePalette,
) -> El {
    let hover = if close { p.danger.alpha(0.18) } else { p.hover };
    let press = if close { p.danger.alpha(0.30) } else { p.selected };
    // Full-height hit target keeps Fitts's-law click area; the hover/press face is an inset
    // rounded button matching the titlebar's icon buttons instead of a full-bleed rectangle.
    el()
        .key(key)
        .role("button")
        .label(label)
        .w(width)
        .h_full()
        .center()
        .hover_group()
        .press_group()
        .child(
            el()
                .size(28.0, 28.0)
                .center()
                .radius(7.0)
                .fill(Color::TRANSPARENT)
                .group_fill(hover)
                .group_press()
                .press(press)
                .child(icon(glyph, 14.0).color(p.text_secondary)),
        )
}
