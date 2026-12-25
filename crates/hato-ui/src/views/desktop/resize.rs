//! Draggable pane resize handles for desktop ThreePane and HorizontalTable layouts.
//!
//! Handles sit in an overlay track centered over each pane seam with an 8 pt hit area
//! and a subtle 2 pt accent highlight on hover or active drag. Double-clicking resets
//! the divider to its default size; releasing commits `UiEffect::SaveSettings` once.

use hato_domain::{AppSettings, DesktopLayout};
use rune::{Color, Cursor, Drag, El, Orientation, Phase, Transition, el, memo};

use super::sidebar::COLLAPSED_WIDTH;
use crate::model::{ActiveResize, AppState, UiEffect};
use crate::theme::ThemePalette;

const HIT_SPAN: f32 = 10.0;
const HALF_HIT: f32 = HIT_SPAN * 0.5;
const THUMB_THICKNESS: f32 = 3.0;
const THUMB_THICKNESS_ACTIVE: f32 = 4.0;
const THUMB_LENGTH: f32 = 28.0;
const THUMB_LENGTH_ACTIVE: f32 = 40.0;
const MIN_READER_WIDTH: f32 = 240.0;
const MIN_TABLE_PANE_HEIGHT: f32 = 150.0;

/// Effective `(sidebar_width, list_width)` clamped to the measured workspace width
/// so the reader pane always keeps at least `MIN_READER_WIDTH`.
pub(super) fn effective_widths(state: &AppState) -> (f32, f32) {
    let total_w = memo::layout_size("desktop-mail")
        .map(|size| size[0])
        .filter(|&w| w > 0.0);
    let sidebar_w = if state.settings.sidebar_collapsed {
        COLLAPSED_WIDTH
    } else {
        let min_s = f32::from(AppSettings::MIN_SIDEBAR_WIDTH);
        let max_s = max_sidebar_width(total_w, state.settings.layout, state.list_width());
        state.sidebar_width().clamp(min_s, max_s)
    };
    let min_l = f32::from(AppSettings::MIN_LIST_WIDTH);
    let max_l = max_list_width(total_w, sidebar_w);
    let list_w = state.list_width().clamp(min_l, max_l);
    (sidebar_w, list_w)
}

/// Effective vertical split ratio for `HorizontalTable`, clamped to keep both panes readable.
pub(super) fn effective_table_ratio(state: &AppState) -> f32 {
    let total_h = memo::layout_size("table-workspace")
        .map(|size| size[1])
        .filter(|&h| h > 0.0);
    let (min_r, max_r) = table_ratio_bounds(total_h);
    state.table_ratio().clamp(min_r, max_r)
}

/// Vertical drag handle on the right edge of the expanded sidebar.
pub(super) fn sidebar_handle(state: &AppState, sidebar_w: f32, p: &ThemePalette) -> El {
    let active = state.active_resize == Some(ActiveResize::Sidebar);
    let total_w = memo::layout_size("desktop-mail")
        .map(|size| size[0])
        .filter(|&w| w > 0.0);
    vertical_handle(
        "resize-handle-sidebar",
        "调整侧边栏宽度",
        sidebar_w - HALF_HIT,
        active,
        p,
        move |s: &mut AppState, d: &mut Drag, _| match d.phase {
            Phase::Down => {
                d.data = sidebar_w;
                s.active_resize = Some(ActiveResize::Sidebar);
            }
            Phase::Move => {
                let min_s = f32::from(AppSettings::MIN_SIDEBAR_WIDTH);
                let max_s = max_sidebar_width(total_w, s.settings.layout, s.list_width());
                s.set_sidebar_width((d.data + d.dx).clamp(min_s, max_s));
            }
            Phase::Up => {
                s.active_resize = None;
                if d.cancelled || d.escaped {
                    s.set_sidebar_width(d.data);
                } else if (s.sidebar_width() - d.data).abs() >= 0.5 {
                    s.queue_effect(UiEffect::SaveSettings);
                }
            }
        },
        |s: &mut AppState| {
            s.reset_sidebar_width();
            s.queue_effect(UiEffect::SaveSettings);
        },
    )
}

/// Vertical drag handle between the message list and reading pane in `ThreePane`.
pub(super) fn list_handle(state: &AppState, sidebar_w: f32, list_w: f32, p: &ThemePalette) -> El {
    let active = state.active_resize == Some(ActiveResize::List);
    let total_w = memo::layout_size("desktop-mail")
        .map(|size| size[0])
        .filter(|&w| w > 0.0);
    vertical_handle(
        "resize-handle-list",
        "调整邮件列表宽度",
        sidebar_w + list_w - HALF_HIT,
        active,
        p,
        move |s: &mut AppState, d: &mut Drag, _| match d.phase {
            Phase::Down => {
                d.data = list_w;
                s.active_resize = Some(ActiveResize::List);
            }
            Phase::Move => {
                let min_l = f32::from(AppSettings::MIN_LIST_WIDTH);
                let cur_sidebar = if s.settings.sidebar_collapsed {
                    COLLAPSED_WIDTH
                } else {
                    s.sidebar_width()
                };
                let max_l = max_list_width(total_w, cur_sidebar);
                s.set_list_width((d.data + d.dx).clamp(min_l, max_l));
            }
            Phase::Up => {
                s.active_resize = None;
                if d.cancelled || d.escaped {
                    s.set_list_width(d.data);
                } else if (s.list_width() - d.data).abs() >= 0.5 {
                    s.queue_effect(UiEffect::SaveSettings);
                }
            }
        },
        |s: &mut AppState| {
            s.reset_list_width();
            s.queue_effect(UiEffect::SaveSettings);
        },
    )
}

/// Horizontal drag handle between the table and reading pane in `HorizontalTable`.
pub(super) fn table_handle(state: &AppState, ratio: f32, p: &ThemePalette) -> El {
    let active = state.active_resize == Some(ActiveResize::Table);
    let total_h = memo::layout_size("table-workspace")
        .map(|size| size[1])
        .filter(|&h| h > 0.0);
    let thumb_w = if active { THUMB_LENGTH_ACTIVE } else { THUMB_LENGTH };
    let thumb_h = if active { THUMB_THICKNESS_ACTIVE } else { THUMB_THICKNESS };
    let thumb = el()
        .w(thumb_w)
        .h(thumb_h)
        .radius(thumb_h * 0.5)
        .fill(if active {
            p.accent
        } else {
            p.border_strong.alpha(0.75)
        })
        .group_fill(if active { p.accent } else { p.accent.alpha(0.85) })
        .a11y_hidden();
    let hit = el()
        .key("resize-handle-table")
        .role("separator")
        .orientation(Orientation::Horizontal)
        .label("调整邮件表格与阅读区高度")
        .pin(Some(0.0), Some(-HALF_HIT), Some(0.0), Some(-HALF_HIT))
        .center()
        .fill(Color::TRANSPARENT)
        .cursor(Cursor::ResizeNs)
        .hover_group()
        .transition(Transition::none())
        .on_drag(move |s: &mut AppState, d: &mut Drag, _| match d.phase {
            Phase::Down => {
                d.data = ratio;
                s.active_resize = Some(ActiveResize::Table);
            }
            Phase::Move => {
                if let Some(h) = total_h {
                    let (min_r, max_r) = table_ratio_bounds(Some(h));
                    let next = (d.data * h + d.dy) / h;
                    s.set_table_ratio(next.clamp(min_r, max_r));
                }
            }
            Phase::Up => {
                s.active_resize = None;
                if d.cancelled || d.escaped {
                    s.set_table_ratio(d.data);
                } else if (s.table_ratio() - d.data).abs() >= 0.001 {
                    s.queue_effect(UiEffect::SaveSettings);
                }
            }
        })
        .on_double_press(|s: &mut AppState| {
            s.reset_table_ratio();
            s.queue_effect(UiEffect::SaveSettings);
        })
        .child(thumb);
    el().key("resize-anchor-table")
        .w_full()
        .h(0.0)
        .shrink()
        .child(hit)
}

#[allow(clippy::too_many_arguments)]
fn vertical_handle(
    key: &'static str,
    label: &'static str,
    left: f32,
    active: bool,
    p: &ThemePalette,
    on_drag: impl Fn(&mut AppState, &mut Drag, &mut rune::Tx) + 'static,
    on_double_press: fn(&mut AppState),
) -> El {
    let thumb_w = if active { THUMB_THICKNESS_ACTIVE } else { THUMB_THICKNESS };
    let thumb_h = if active { THUMB_LENGTH_ACTIVE } else { THUMB_LENGTH };
    let thumb = el()
        .w(thumb_w)
        .h(thumb_h)
        .radius(thumb_w * 0.5)
        .fill(if active {
            p.accent
        } else {
            p.border_strong.alpha(0.75)
        })
        .group_fill(if active { p.accent } else { p.accent.alpha(0.85) })
        .a11y_hidden();
    el().key(key)
        .role("separator")
        .orientation(Orientation::Vertical)
        .label(label)
        .pin(Some(left.max(0.0)), Some(0.0), None, Some(0.0))
        .w(HIT_SPAN)
        .center()
        .fill(Color::TRANSPARENT)
        .cursor(Cursor::ResizeEw)
        .hover_group()
        .transition(Transition::none())
        .on_drag(on_drag)
        .on_double_press(on_double_press)
        .child(thumb)
}

fn max_sidebar_width(total_w: Option<f32>, layout: DesktopLayout, list_w: f32) -> f32 {
    let min_s = f32::from(AppSettings::MIN_SIDEBAR_WIDTH);
    let cap_s = f32::from(AppSettings::MAX_SIDEBAR_WIDTH);
    let Some(w) = total_w else {
        return cap_s;
    };
    let reserved = match layout {
        DesktopLayout::ThreePane => list_w.max(f32::from(AppSettings::MIN_LIST_WIDTH)) + MIN_READER_WIDTH,
        DesktopLayout::HorizontalTable => MIN_READER_WIDTH,
    };
    (w - reserved).min(cap_s).max(min_s)
}

fn max_list_width(total_w: Option<f32>, sidebar_w: f32) -> f32 {
    let min_l = f32::from(AppSettings::MIN_LIST_WIDTH);
    let cap_l = f32::from(AppSettings::MAX_LIST_WIDTH);
    let Some(w) = total_w else {
        return cap_l;
    };
    (w - sidebar_w - MIN_READER_WIDTH).min(cap_l).max(min_l)
}

fn table_ratio_bounds(total_h: Option<f32>) -> (f32, f32) {
    let base_min = f32::from(AppSettings::MIN_TABLE_RATIO_PERMILLE) / 1000.0;
    let base_max = f32::from(AppSettings::MAX_TABLE_RATIO_PERMILLE) / 1000.0;
    let Some(h) = total_h else {
        return (base_min, base_max);
    };
    let min_r = (MIN_TABLE_PANE_HEIGHT / h).clamp(base_min, 0.48);
    let max_r = (1.0 - MIN_TABLE_PANE_HEIGHT / h).clamp(0.52, base_max);
    (min_r, max_r)
}
