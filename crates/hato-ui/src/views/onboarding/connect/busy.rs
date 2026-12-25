//! Frozen connect view while a real login is in flight: unified account + status card.
use hato_domain::SyncState;
use rune::tok::type_;
use rune::{El, TextStyle, Transition, col, el, icon, row, text};

use super::super::widgets;
use super::{actions, preview};
use crate::model::AppState;
use crate::model::onboarding::preset_defaults;
use crate::theme::ThemePalette;
use crate::theme::icons;

pub(super) fn panel(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let px = if mobile { 16.0 } else { 32.0 };
    let content = col()
        .key("onboarding-connect-form")
        .w_full()
        .gap(14.0)
        .min_w(0.0)
        .child(waiting_card(state, p, mobile));
    let body = col()
        .key("onboarding-connect-body")
        .w_full()
        .max_w(804.0)
        .gap(18.0)
        .px(px)
        .pt(if mobile { 16.0 } else { super::DESKTOP_TOP_PAD })
        .pb(if mobile { 24.0 } else { 26.0 })
        .child(busy_heading(state, p));
    let body = if mobile {
        body.child(content)
    } else {
        body.child(
            row()
                .key("onboarding-connect-grid")
                .w_full()
                .items_start()
                .gap(48.0)
                .child(col().w(360.0).shrink().min_w(0.0).child(content))
                .child(col().grow(1.0).min_w(0.0).child(preview::panel(state, p))),
        )
    };
    body.child(actions::bar(state, p, mobile))
}

fn busy_heading(state: &AppState, p: &ThemePalette) -> El {
    let (title, subtitle) = match &state.sync_state {
        SyncState::WaitingOAuth { .. } => (
            "在浏览器中完成授权",
            "已打开系统浏览器，确认授权后会自动返回 Hato。",
        ),
        SyncState::Syncing { .. } => (
            "正在同步你的邮件",
            "连接已建立，正在拉取收件箱内容。",
        ),
        _ => (
            "正在连接你的邮箱",
            "正在验证账号与服务器连接，请稍候。",
        ),
    };
    col()
        .key("onboarding-connect-heading")
        .gap(4.0)
        .child(
            text(title)
                .font(TextStyle::new(20.0, 600.0))
                .color(p.text_primary),
        )
        .child(
            text(subtitle)
                .font(type_::BODY)
                .color(p.text_secondary)
                .wrap(),
        )
}

fn waiting_card(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let form = &state.onboarding;
    let email = form.email.text.trim();
    let provider = match form.preset {
        hato_domain::ProviderPresetId::Custom => "自定义服务器",
        preset => preset_defaults(preset).label,
    };
    let (primary, secondary) = if email.is_empty() {
        (format!("{provider} 账号"), "浏览器授权登录")
    } else {
        (email.to_owned(), provider)
    };
    let (glyph, status_title, status_detail) = match &state.sync_state {
        SyncState::WaitingOAuth { .. } => (
            &icons::EXTERNAL_LINK,
            "等待浏览器授权…".to_owned(),
            "请在浏览器中完成授权，完成后会自动返回 Hato".to_owned(),
        ),
        SyncState::Syncing { detail } => (
            &icons::REFRESH,
            "正在同步邮件…".to_owned(),
            detail.clone(),
        ),
        _ => (
            &icons::REFRESH,
            "正在连接服务器…".to_owned(),
            "正在验证账号与服务器连接".to_owned(),
        ),
    };

    let account_row = row()
        .w_full()
        .items_center()
        .gap(12.0)
        .child(widgets::provider_brand_badge(form.preset, p))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(primary.clone())
                        .key("onboarding-busy-email")
                        .font(TextStyle::new(14.5, 600.0))
                        .color(p.text_primary)
                        .wrap_anywhere(),
                )
                .child(
                    text(secondary)
                        .font(type_::LABEL)
                        .color(p.text_muted),
                ),
        );

    let status_row = row()
        .key("onboarding-sync-banner")
        .role("status")
        .label(status_title.clone())
        .w_full()
        .items_start()
        .gap(10.0)
        .transition(Transition::offset(0.0, 6.0).combined(Transition::opacity()))
        .child(
            row()
                .size(28.0, 28.0)
                .center()
                .shrink()
                .radius(14.0)
                .fill(p.accent.alpha(0.12))
                .child(icon(glyph, 14.0).color(p.accent)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(status_title)
                        .key("onboarding-sync-title")
                        .font(type_::TITLE)
                        .color(p.text_primary)
                        .w_full()
                        .min_w(0.0)
                        .wrap_anywhere(),
                )
                .child(
                    text(status_detail)
                        .key("onboarding-sync-detail")
                        .font(type_::LABEL)
                        .color(p.text_secondary)
                        .w_full()
                        .min_w(0.0)
                        .wrap_anywhere(),
                ),
        );

    let mut card = col()
        .key("onboarding-busy-summary")
        .role("status")
        .label(primary)
        .w_full()
        .gap(14.0)
        .px(16.0)
        .py(16.0)
        .radius(12.0)
        .fill(p.sidebar)
        .border(1.0, p.border)
        .child(account_row)
        .child(el().w_full().h(1.0).fill(p.divider))
        .child(status_row);

    if matches!(state.sync_state, SyncState::WaitingOAuth { .. }) {
        card = card.child(
            row()
                .key("onboarding-cancel-oauth")
                .role("button")
                .label("取消授权")
                .w_full()
                .h(if mobile { 44.0 } else { 36.0 })
                .items_center()
                .justify_center()
                .radius(8.0)
                .fill(p.raised)
                .border(1.0, p.border)
                .hover(p.hover)
                .press(p.selected)
                .press_scale(0.98)
                .on_press(|s: &mut AppState| s.cancel_onboarding_oauth())
                .child(text("取消授权").font(type_::LABEL).color(p.text_secondary)),
        );
    }

    row().w_full().child(card)
}
