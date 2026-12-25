//! Quiet miniature Hato window preview reflecting the real account form state.
use hato_domain::SyncState;
use rune::{El, TextStyle, col, el, icon, row, text};

use super::status::{self, Tone};
use crate::model::AppState;
use crate::model::onboarding::{is_valid_email, preset_defaults};
use crate::theme::ThemePalette;
use crate::theme::icons;

pub(super) fn panel(state: &AppState, p: &ThemePalette) -> El {
    col()
        .key("onboarding-preview")
        .w_full()
        .min_w(0.0)
        .pt(22.0)
        .child(
            col()
                .w_full()
                .radius(10.0)
                .fill(p.sidebar)
                .border(1.0, p.border)
                .clip_rounded(10.0)
                .child(window_bar(p))
                .child(
                    row()
                        .w_full()
                        .h(274.0)
                        .items_stretch()
                        .child(preview_sidebar(state, p))
                        .child(preview_list(state, p)),
                ),
        )
}

fn window_bar(p: &ThemePalette) -> El {
    let mut dots = row().items_center().gap(5.0);
    for _ in 0..3 {
        dots = dots.child(el().size(7.0, 7.0).radius(3.5).fill(p.border_strong).opacity(0.65));
    }
    row()
        .w_full()
        .h(26.0)
        .shrink()
        .items_center()
        .gap(6.0)
        .px(10.0)
        .fill(p.sidebar)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(dots)
        .child(
            text("Hato — 统一收件箱")
                .font(TextStyle::new(11.0, 400.0))
                .color(p.text_muted),
        )
}

fn preview_sidebar(state: &AppState, p: &ThemePalette) -> El {
    let form = &state.onboarding;
    let email = form.email.text.trim();
    let has_email = is_valid_email(email) && form.shows_credentials();
    let display = if has_email { email.to_owned() } else { "你的邮箱".to_owned() };
    let provider = if has_email {
        match form.preset {
            hato_domain::ProviderPresetId::Custom => "自定义服务器".to_owned(),
            preset => preset_defaults(preset).label.to_owned(),
        }
    } else {
        String::new()
    };
    let account = row()
        .key("onboarding-preview-account")
        .w_full()
        .items_center()
        .gap(6.0)
        .child(el().size(6.0, 6.0).shrink().radius(3.0).fill(dot_color(state, p)))
        .child(
            text(display)
                .font(TextStyle::new(11.0, 400.0))
                .color(if has_email { p.text_primary } else { p.text_muted })
                .truncate(),
        );
    let mut account_chip = col()
        .w_full()
        .gap(2.0)
        .px(8.0)
        .py(6.0)
        .radius(6.0)
        .fill(p.raised)
        .border(1.0, p.divider)
        .child(account);
    if !provider.is_empty() {
        account_chip = account_chip.child(
            text(provider)
                .font(TextStyle::new(10.0, 400.0))
                .color(p.text_muted)
                .w_full()
                .pl(12.0)
                .truncate(),
        );
    }
    col()
        .w(142.0)
        .h_full()
        .shrink()
        .gap(2.0)
        .px(8.0)
        .py(10.0)
        .fill(p.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.border)
        .child(nav_item("统一收件箱", &icons::INBOX, true, p))
        .child(nav_item("星标", &icons::STAR, false, p))
        .child(nav_item("已发送", &icons::SEND, false, p))
        .child(
            text("账户")
                .font(TextStyle::new(10.5, 400.0))
                .color(p.text_muted)
                .w_full()
                .px(8.0)
                .pt(12.0)
                .pb(4.0),
        )
        .child(account_chip)
}

fn nav_item(label: &'static str, glyph: &'static rune::Icon, active: bool, p: &ThemePalette) -> El {
    row()
        .w_full()
        .h(25.0)
        .shrink()
        .items_center()
        .gap(7.0)
        .px(8.0)
        .radius(5.0)
        .fill(if active { p.selected } else { p.sidebar })
        .child(
            icon(glyph, 12.0)
                .color(if active { p.accent } else { p.text_secondary }),
        )
        .child(
            text(label)
                .font(TextStyle::new(11.5, if active { 500.0 } else { 400.0 }))
                .color(if active { p.text_primary } else { p.text_secondary })
                .truncate(),
        )
}

fn preview_list(state: &AppState, p: &ThemePalette) -> El {
    let (message, tone) = status::preview_status(state);
    col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(p.list)
        .child(
            row()
                .w_full()
                .shrink()
                .items_center()
                .px(12.0)
                .py(8.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
                .child(
                    text("收件箱")
                        .font(TextStyle::new(11.5, 500.0))
                        .color(p.text_secondary),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .center()
                .px(16.0)
                .child(
                    row()
                        .key("onboarding-preview-status")
                        .role("status")
                        .label(message.clone())
                        .w_full()
                        .min_w(0.0)
                        .child(
                            text(message)
                                .key("onboarding-preview-status-text")
                                .font(TextStyle::new(11.5, 400.0))
                                .color(status::tone_color(tone, p))
                                .w_full()
                                .min_w(0.0)
                                .wrap_anywhere(),
                        ),
                ),
        )
}

fn dot_color(state: &AppState, p: &ThemePalette) -> rune::Color {
    if !state.onboarding.connected && !state.sync_state.is_busy() {
        return p.border_strong;
    }
    if matches!(state.sync_state, SyncState::Error(_)) {
        p.danger
    } else if state.sync_state.is_busy() {
        p.accent
    } else {
        status::tone_color(Tone::Ready, p)
    }
}
