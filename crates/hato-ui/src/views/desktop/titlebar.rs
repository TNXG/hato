//! Custom desktop window titlebar: brand, navigation shortcuts, command trigger, theme toggle,
//! and window controls, with draggable empty stretches.

#[path = "titlebar_progress.rs"]
mod titlebar_progress;

use hato_domain::{AccountId, Draft, SyncState, ThemeMode};
use rune::tok::type_;
use rune::{El, GridTrack, Icon, col, el, icon, row, text};

use super::titlebar_window::window_controls;
use crate::components::{divider, hato_brand_mark, hover_tooltip};
use crate::model::{AppState, Route, SettingsSection, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons;

/// Height of the custom desktop titlebar in logical points.
pub const TITLEBAR_HEIGHT: f32 = 40.0;

/// Full-width 40pt Z1 tonal titlebar with draggable stretches and clickable controls.
pub fn titlebar_view(state: &AppState, p: &ThemePalette, maximized: bool) -> El {
    let onboarding = matches!(state.active_route, Route::Onboarding);
    let mut leading = row()
        .key("titlebar-leading")
        .items_center()
        .gap(6.0)
        .pl(10.0)
        .shrink()
        .child(brand(state, p));
    if !onboarding {
        leading = leading
            .child(sidebar_toggle(state, p))
            .child(compose_button(state, p))
            .child(sync_button(p));
        if let Some(status) = sync_status(state, p) {
            leading = leading.child(status);
        }
    }
    let bar = if onboarding {
        row()
            .key("titlebar-bar")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .fill(p.sidebar)
            .grid_columns(&[GridTrack::fr(1.0), GridTrack::auto(), GridTrack::fr(1.0)])
            .child(
                row()
                    .key("titlebar-left-slot")
                    .h_full()
                    .items_center()
                    .min_w(0.0)
                    .child(leading)
                    .child(drag_stretch("titlebar-drag-left")),
            )
            .child(titlebar_progress::progress(state, p))
            .child(
                row()
                    .key("titlebar-right-slot")
                    .h_full()
                    .items_center()
                    .min_w(0.0)
                    .child(drag_stretch("titlebar-drag-right"))
                    .child(trailing(state, p, true, maximized)),
            )
    } else {
        row()
            .key("titlebar-bar")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .fill(p.sidebar)
            .child(leading)
            .child(drag_stretch("titlebar-drag-left"))
            .child(center_search(p))
            .child(drag_stretch("titlebar-drag-right"))
            .child(trailing(state, p, false, maximized))
    };
    col()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .shrink()
        .fill(p.sidebar)
        .child(bar)
        .child(divider(p))
}

fn drag_stretch(key: &'static str) -> El {
    el()
        .key(key)
        .window_drag()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
}

fn brand(state: &AppState, p: &ThemePalette) -> El {
    let has_accounts = !state.accounts.is_empty();
    row()
        .key("titlebar-brand")
        .role("button")
        .label("Hato")
        .w_fit()
        .items_center()
        .gap(7.0)
        .px(6.0)
        .py(4.0)
        .radius(6.0)
        .hover(p.hover)
        .press(p.selected)
        .on_press(move |s: &mut AppState| if has_accounts { s.open_mail(); })
        .child(hato_brand_mark(18.0))
        .child(text("Hato").font(type_::TITLE).color(p.text_primary))
}

fn sidebar_toggle(state: &AppState, p: &ThemePalette) -> El {
    let collapsed = state.settings.sidebar_collapsed;
    let glyph: &'static Icon = if collapsed {
        &icons::PANEL_LEFT_OPEN
    } else {
        &icons::PANEL_LEFT_CLOSE
    };
    let label = if collapsed { "展开侧栏" } else { "收起侧栏" };
    let button = icon_button("titlebar-sidebar-toggle", glyph, label, 15.0, p)
        .on_press(|s: &mut AppState| {
            s.toggle_sidebar();
            s.queue_effect(UiEffect::SaveSettings);
        });
    hover_tooltip(button, "titlebar-sidebar-toggle", label, Some("Cmd+B"))
}

fn compose_button(state: &AppState, p: &ThemePalette) -> El {
    let draft = blank_draft(state);
    row()
        .key("titlebar-compose")
        .role("button")
        .label("写邮件")
        .w_fit()
        .h(28.0)
        .items_center()
        .gap(5.0)
        .px(10.0)
        .radius(7.0)
        .fill(p.accent)
        .hover(p.accent.alpha(0.88))
        .press(p.accent.alpha(0.74))
        .on_press(move |s: &mut AppState| s.open_compose(draft.clone()))
        .child(icon(&icons::PLUS, 14.0).color(p.accent_ink))
        .child(text("写邮件").font(type_::LABEL).color(p.accent_ink))
}

fn blank_draft(state: &AppState) -> Draft {
    let account_id = state
        .accounts
        .first()
        .map(|account| account.id.clone())
        .unwrap_or_else(|| AccountId::from("local"));
    Draft {
        id: format!("draft-new-{}", state.messages.len()),
        account_id,
        in_reply_to: None,
        to: Vec::new(),
        cc: Vec::new(),
        bcc: Vec::new(),
        subject: String::new(),
        body_markdown: String::new(),
        quoted_original: None,
        pgp_encrypt: false,
        pgp_sign: false,
        attachments: Vec::new(),
    }
}

fn sync_button(p: &ThemePalette) -> El {
    let button = icon_button("titlebar-sync", &icons::REFRESH, "同步邮件", 15.0, p)
        .on_press(|s: &mut AppState| s.queue_effect(UiEffect::RefreshInbox));
    hover_tooltip(button, "titlebar-sync", "同步邮件", Some("G"))
}

fn sync_status(state: &AppState, p: &ThemePalette) -> Option<El> {
    let (label, tone) = match &state.sync_state {
        SyncState::Idle => return None,
        SyncState::Connecting => ("连接中…", p.text_muted),
        SyncState::Syncing { .. } => ("同步中…", p.text_muted),
        SyncState::WaitingOAuth { .. } => ("等待授权…", p.text_muted),
        SyncState::Error(_) => ("同步失败", p.danger),
    };
    Some(
        text(label)
            .key("titlebar-sync-status")
            .role("status")
            .label(label)
            .font(type_::LABEL)
            .color(tone)
            .px(2.0),
    )
}

fn center_search(p: &ThemePalette) -> El {
    row()
        .key("titlebar-search")
        .role("button")
        .label("搜索邮件或命令")
        .w(240.0)
        .shrink_by(20.0)
        .h(28.0)
        .items_center()
        .gap(7.0)
        .px(9.0)
        .radius(7.0)
        .fill(p.list)
        .border(1.0, p.border)
        .hover(p.hover)
        .press(p.selected)
        .on_press(|s: &mut AppState| s.open_command_palette())
        .child(icon(&icons::SEARCH, 14.0).color(p.text_muted))
        .child(
            text("搜索邮件或命令…")
                .font(type_::LABEL)
                .color(p.text_muted)
                .grow(1.0)
                .truncate(),
        )
        .child(text("⌘K").font(type_::LABEL).color(p.text_muted))
}

fn trailing(state: &AppState, p: &ThemePalette, onboarding: bool, maximized: bool) -> El {
    let mut bar = row()
        .key("titlebar-trailing")
        .items_center()
        .gap(2.0);
    let dark = matches!(state.settings.theme, ThemeMode::SumiDark);
    let theme_glyph: &'static Icon = if dark { &icons::SUN } else { &icons::MOON };
    let theme = icon_button("titlebar-theme", theme_glyph, "切换主题", 15.0, p)
        .on_press(|s: &mut AppState| {
            s.toggle_theme();
            s.queue_effect(UiEffect::SaveSettings);
        });
    bar = bar.child(hover_tooltip(
        theme,
        "titlebar-theme",
        "切换浅色 / 深色主题",
        None,
    ));
    if !onboarding {
        let settings = icon_button("titlebar-settings", &icons::SETTINGS, "设置", 15.0, p)
            .on_press(|s: &mut AppState| {
                if matches!(s.active_route, Route::Settings(_)) {
                    s.open_mail();
                } else {
                    s.open_settings(SettingsSection::Accounts);
                }
            });
        bar = bar.child(hover_tooltip(settings, "titlebar-settings", "设置", Some("Cmd+,")));
    }
    bar.child(el().w(1.0).h(18.0).fill(p.border).mx(6.0))
        .child(window_controls(p, maximized))
}

fn icon_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    size: f32,
    p: &ThemePalette,
) -> El {
    el()
        .key(key)
        .role("button")
        .label(label)
        .size(28.0, 28.0)
        .center()
        .radius(7.0)
        .hover(p.hover)
        .press(p.selected)
        .child(icon(glyph, size).color(p.text_secondary))
}

