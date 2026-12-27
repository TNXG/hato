//! Reusable styled primitives shared by hato's sidebar, list, reader, and mobile views.
//!
//! Depth comes from [`ThemePalette`] tonal surfaces, filter tabs are underline text tabs (never
//! pills), desktop icon buttons carry visible borders while mobile icons stay bare, and tooltips
//! show the action label plus its keyboard shortcut.

use hato_domain::{FilterTab, MessageSummary, Tag};
use rune::tok::type_;
use rune::{Color, El, HelpKey, Icon, IntoMemoKey, col, el, hairline, icon, row, text};

use crate::model::{AppState, UiEffect};
use crate::theme::icons;
use crate::theme::ThemePalette;

/// A tonal surface pane: fill + hairline edge, sized by its caller.
pub fn tonal_pane(key: impl IntoMemoKey, fill: Color, palette: &ThemePalette) -> El {
    col()
        .key(key)
        .fill(fill)
        .border(1.0, palette.border)
        .min_w(0.0)
        .min_h(0.0)
}

/// Underline text filter tab (`全部 / 未读 / 星标 / 附件 / 已签名`); active tab shows an accent rule.
pub fn underline_filter_tab(tab: FilterTab, active: bool, palette: &ThemePalette) -> El {
    let ink = if active { palette.text_primary } else { palette.text_secondary };
    let underline = if active { palette.accent } else { Color::TRANSPARENT };
    col()
        .key(format!("filter-tab-{}", tab.label()))
        .role("tab")
        .label(tab.label())
        .checked(active)
        .items_center()
        .gap(6.0)
        .px(10.0)
        .pt(8.0)
        .hover(palette.hover)
        .child(text(tab.label()).font(type_::LABEL).color(ink))
        .child(el().h(2.0).w_full().radius(1.0).fill(underline))
}

/// Bordered desktop toolbar icon button with a clear hit target; callers chain `.on_press`.
pub fn desktop_icon_button(
    key: impl IntoMemoKey,
    glyph: &'static Icon,
    palette: &ThemePalette,
) -> El {
    el()
        .key(key)
        .role("button")
        .size(30.0, 30.0)
        .center()
        .radius(8.0)
        .fill(palette.raised)
        .border(1.0, palette.border)
        .hover(palette.hover)
        .press(palette.selected)
        .child(icon(glyph, 15.0).color(palette.text_secondary))
}

/// Bare mobile header icon with a 40 pt hit target and no box chrome.
pub fn mobile_bare_icon(
    key: impl IntoMemoKey,
    glyph: &'static Icon,
    palette: &ThemePalette,
) -> El {
    el()
        .key(key)
        .role("button")
        .size(40.0, 40.0)
        .center()
        .radius(20.0)
        .hover(palette.hover)
        .press(palette.selected)
        .child(icon(glyph, 20.0).color(palette.text_primary))
}

pub(crate) fn read_toggle_button(
    key: &'static str,
    message: &MessageSummary,
    mobile: bool,
    palette: &ThemePalette,
) -> El {
    let (glyph, label) = if message.is_read {
        (&icons::MAIL, "标记为未读")
    } else {
        (&icons::MAIL_OPEN, "标记为已读")
    };
    let id = message.id.clone();
    let button = if mobile {
        mobile_bare_icon(key, glyph, palette)
    } else {
        desktop_icon_button(key, glyph, palette)
    };
    button.label(label).help(label)
        .on_press(move |s: &mut AppState| s.queue_effect(UiEffect::ToggleRead(id.clone())))
}

/// Wires Rune's hover tooltip + shortcut keycap to `trigger` and records the hovered id in state.
pub fn hover_tooltip(
    trigger: El,
    id: &'static str,
    label: impl Into<String>,
    shortcut: Option<&'static str>,
) -> El {
    let trigger = trigger.help(label);
    let trigger = match shortcut {
        Some(keys) => trigger.help_keys([HelpKey::text(keys)]),
        None => trigger,
    };
    trigger.on_hover_change(move |state: &mut AppState, inside, _| {
        state.set_hovered_tooltip(inside.then_some(id));
    })
}

/// Coloured tag badge: swatch dot + name on a lightly tinted surface.
pub fn tag_badge(tag: &Tag, palette: &ThemePalette) -> El {
    let swatch = rune::hex(&tag.color_hex).unwrap_or(palette.accent);
    row()
        .key(format!("tag-badge-{}", tag.id))
        .label(tag.name.clone())
        .w_fit()
        .gap(5.0)
        .center_y()
        .px(7.0)
        .py(2.0)
        .radius(6.0)
        .fill(swatch.alpha(0.14))
        .border(1.0, swatch.alpha(0.30))
        .child(el().size(7.0, 7.0).radius(3.5).fill(swatch))
        .child(text(tag.name.clone()).font(type_::LABEL).color(palette.text_primary))
}

/// Hairline divider between rows or sections.
pub fn divider(palette: &ThemePalette) -> El {
    hairline(palette.divider).w_full()
}

/// Two-tone hato brand mark: the folded left wing in purple-blue and the ascending right wing
/// in sky blue, stacked at the same `(0, 0)` origin so their 24pt paths join cleanly.
pub fn hato_brand_mark(size: f32) -> El {
    let left = icon(&icons::HATO_MARK_LEFT, size)
        .key("hato-brand-mark-left")
        .absolute(0.0, 0.0)
        .color(rune::hex("#7777AA").unwrap());
    let right = icon(&icons::HATO_MARK_RIGHT, size)
        .key("hato-brand-mark-right")
        .absolute(0.0, 0.0)
        .color(rune::hex("#77BBDD").unwrap());
    el()
        .key("hato-brand-mark")
        .size(size, size)
        .child(left)
        .child(right)
}
