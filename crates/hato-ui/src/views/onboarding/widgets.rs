//! Shared onboarding widgets: text fields, TLS toggles, auth guidance, banners, and OAuth buttons.

use hato_domain::{ProviderPresetId, SyncState, TlsMode};
use rune::tok::type_;
use rune::{El, TextEdit, Tx, Transition, col, el, icon, row, text};
use rune_kit::{Kit, TextInput};

use crate::model::AppState;
use crate::model::onboarding::{
    builtin_oauth_client_id, preset_defaults, preset_monogram, provider_auth_hint,
};
use crate::theme::ThemePalette;
use crate::theme::icons;

#[allow(clippy::too_many_arguments)]
pub(super) fn field(
    kit: &Kit,
    p: &ThemePalette,
    label: &str,
    key: &'static str,
    edit: &TextEdit,
    placeholder: &str,
    secure: bool,
    mobile: bool,
    on_edit: impl for<'a> Fn(&'a mut AppState) -> &'a mut TextEdit + 'static,
    on_change: Option<fn(&mut AppState, &mut Tx)>,
) -> El {
    let mut input = TextInput::new(edit)
        .placeholder(placeholder)
        .label(label)
        .width(None);
    if secure {
        input = input.secure();
    }
    if mobile {
        input = input.height(44.0);
    }
    input = input.on_edit(on_edit);
    if let Some(change) = on_change {
        input = input.on_change(change);
    }
    let input = input.build(kit).key(key).w_full().min_w(0.0);
    col()
        .key(format!("{key}-field"))
        .w_full()
        .gap(5.0)
        .child(text(label.to_owned()).font(type_::LABEL).color(p.text_muted))
        .child(input)
}

pub(super) fn tls_toggle(
    key: &'static str,
    mode: TlsMode,
    p: &ThemePalette,
    mobile: bool,
    on_press: fn(&mut AppState),
) -> El {
    let label = match mode {
        TlsMode::ImplicitTls => "隐式 TLS",
        TlsMode::StartTls => "STARTTLS",
    };
    col()
        .w_fit()
        .gap(5.0)
        .child(text("传输加密").font(type_::LABEL).color(p.text_muted))
        .child(
            row()
                .key(key)
                .role("button")
                .label(label)
                .w_fit()
                .h(if mobile { 44.0 } else { 30.0 })
                .items_center()
                .gap(5.0)
                .px(10.0)
                .radius(7.0)
                .fill(p.raised)
                .border(1.0, p.border)
                .hover(p.hover)
                .press(p.selected)
                .press_scale(0.98)
                .on_press(on_press)
                .child(icon(&icons::LOCK, 13.0).color(p.text_secondary))
                .child(text(label).font(type_::LABEL).color(p.text_primary)),
        )
}

pub(super) fn auth_hint(state: &AppState, p: &ThemePalette) -> El {
    let form = &state.onboarding;
    let has_builtin = builtin_oauth_client_id(form.preset).is_some();
    let hint = provider_auth_hint(form.preset, form.use_oauth2, has_builtin);
    row()
        .key("onboarding-auth-hint")
        .w_full()
        .items_start()
        .gap(8.0)
        .px(10.0)
        .py(9.0)
        .radius(8.0)
        .fill(p.sidebar)
        .border(1.0, p.border)
        .child(icon(&icons::SHIELD_CHECK, 14.0).color(p.accent))
        .child(
            text(hint)
                .font(type_::LABEL)
                .color(p.text_secondary)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}

/// Direct OAuth quick-login buttons separated by a centered horizontal divider.
pub(super) fn oauth_section(p: &ThemePalette, mobile: bool) -> Option<El> {
    let providers: Vec<ProviderPresetId> = ProviderPresetId::ALL
        .into_iter()
        .filter(|&preset| {
            preset_defaults(preset).supports_oauth2 && builtin_oauth_client_id(preset).is_some()
        })
        .collect();
    if providers.is_empty() {
        return None;
    }
    let divider = row()
        .key("onboarding-oauth-divider")
        .w_full()
        .items_center()
        .gap(10.0)
        .child(el().grow(1.0).h(1.0).fill(p.divider))
        .child(text("或快捷登录").font(type_::LABEL).color(p.text_muted))
        .child(el().grow(1.0).h(1.0).fill(p.divider));
    let mut section = col()
        .key("onboarding-oauth-section")
        .w_full()
        .gap(10.0)
        .pt(4.0)
        .child(divider);
    for chunk in providers.chunks(2) {
        let mut buttons = row().w_full().gap(8.0).items_stretch();
        for &preset in chunk {
            buttons = buttons.child(oauth_button(preset, p, mobile));
        }
        section = section.child(buttons);
    }
    Some(section)
}

fn oauth_button(preset: ProviderPresetId, p: &ThemePalette, mobile: bool) -> El {
    let label = preset_defaults(preset).label;
    row()
        .key(format!("onboarding-oauth-{}", preset.as_str()))
        .role("button")
        .label(label)
        .grow(1.0)
        .min_w(0.0)
        .h(if mobile { 44.0 } else { 38.0 })
        .items_center()
        .justify_center()
        .gap(8.0)
        .px(12.0)
        .radius(8.0)
        .fill(p.raised)
        .border(1.0, p.border)
        .hover(p.hover)
        .press(p.selected)
        .press_scale(0.98)
        .on_press(move |s: &mut AppState| s.start_onboarding_oauth(preset))
        .child(provider_oauth_icon(preset, 16.0, p))
        .child(
            text(label)
                .font(type_::LABEL)
                .color(p.text_primary)
                .truncate(),
        )
}

/// Detects TLS handshake EOF/reset on mail ports, typically caused by a proxy blocking 993/465/587.
pub(super) fn is_mail_port_tls_eof(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    let eof = lower.contains("tls handshake eof")
        || lower.contains("connection closed before the tls handshake completed")
        || lower.contains("unexpected eof");
    let mail = lower.contains("imap")
        || lower.contains("smtp")
        || lower.contains(":993")
        || lower.contains(":465")
        || lower.contains(":587")
        || lower.contains(":143");
    eof && mail
}

/// Square rounded provider icon badge shared by busy and connected summary cards.
pub(super) fn provider_brand_badge(preset: ProviderPresetId, p: &ThemePalette) -> El {
    let glyph = match preset {
        ProviderPresetId::Gmail | ProviderPresetId::Outlook | ProviderPresetId::Fastmail => {
            provider_oauth_icon(preset, 18.0, p)
        }
        _ => text(preset_monogram(preset))
            .font(rune::TextStyle::new(14.0, 600.0))
            .color(p.accent),
    };
    row()
        .size(36.0, 36.0)
        .center()
        .shrink()
        .radius(9.0)
        .fill(p.raised)
        .border(1.0, p.border)
        .child(glyph)
}

fn provider_oauth_icon(preset: ProviderPresetId, size: f32, p: &ThemePalette) -> El {
    match preset {
        ProviderPresetId::Gmail => el()
            .size(size, size)
            .shrink()
            .child(icon(&icons::GOOGLE_BLUE, size).absolute(0.0, 0.0).color(rune::hex("#4285F4").unwrap()))
            .child(icon(&icons::GOOGLE_GREEN, size).absolute(0.0, 0.0).color(rune::hex("#34A853").unwrap()))
            .child(icon(&icons::GOOGLE_YELLOW, size).absolute(0.0, 0.0).color(rune::hex("#FBBC05").unwrap()))
            .child(icon(&icons::GOOGLE_RED, size).absolute(0.0, 0.0).color(rune::hex("#EA4335").unwrap())),
        ProviderPresetId::Outlook => el()
            .size(size, size)
            .shrink()
            .child(icon(&icons::MICROSOFT_RED, size).absolute(0.0, 0.0).color(rune::hex("#F25022").unwrap()))
            .child(icon(&icons::MICROSOFT_GREEN, size).absolute(0.0, 0.0).color(rune::hex("#7FBA00").unwrap()))
            .child(icon(&icons::MICROSOFT_BLUE, size).absolute(0.0, 0.0).color(rune::hex("#00A4EF").unwrap()))
            .child(icon(&icons::MICROSOFT_YELLOW, size).absolute(0.0, 0.0).color(rune::hex("#FFB900").unwrap())),
        ProviderPresetId::Fastmail => icon(&icons::FASTMAIL_MARK, size).color(p.accent),
        _ => icon(&icons::LOCK, size).color(p.text_secondary),
    }
}

pub(super) fn sync_banner(state: &AppState, p: &ThemePalette, mobile: bool) -> Option<El> {
    let (tone, glyph, title, detail) = match &state.sync_state {
        SyncState::Idle => return None,
        SyncState::Connecting => (
            p.accent,
            &icons::REFRESH,
            "正在连接服务器…".to_owned(),
            "正在验证账号与服务器连接".to_owned(),
        ),
        SyncState::Syncing { detail } => (
            p.accent,
            &icons::REFRESH,
            "正在同步邮件…".to_owned(),
            detail.clone(),
        ),
        SyncState::WaitingOAuth { .. } => (
            p.accent,
            &icons::LOCK,
            "等待浏览器授权…".to_owned(),
            "请在浏览器中完成授权，完成后会自动返回 Hato".to_owned(),
        ),
        SyncState::Error(message) if is_mail_port_tls_eof(message) => (
            p.danger,
            &icons::X,
            "登录失败：邮件端口连接被提前断开".to_owned(),
            "当前代理节点可能拦截了邮件端口（993 / 465 / 587）。Outlook、QQ、163 可在代理中设为直连，Gmail 请更换支持邮件端口的节点后重试。".to_owned(),
        ),
        SyncState::Error(message) => (
            p.danger,
            &icons::X,
            format!("登录失败：{message}"),
            "请检查邮箱地址、密码或服务器设置后重试".to_owned(),
        ),
    };
    let mut banner = row()
        .key("onboarding-sync-banner")
        .role("status")
        .label(title.clone())
        .w_full()
        .gap(8.0)
        .items_center()
        .px(10.0)
        .py(8.0)
        .radius(8.0)
        .fill(tone.alpha(0.12))
        .border(1.0, tone.alpha(0.32))
        .transition(Transition::offset(0.0, 8.0).combined(Transition::opacity()))
        .child(icon(glyph, 15.0).color(tone))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title)
                        .key("onboarding-sync-title")
                        .font(type_::LABEL)
                        .color(tone)
                        .w_full()
                        .min_w(0.0)
                        .wrap_anywhere(),
                )
                .child(
                    text(detail)
                        .key("onboarding-sync-detail")
                        .font(type_::LABEL)
                        .color(p.text_secondary)
                        .w_full()
                        .min_w(0.0)
                        .wrap_anywhere(),
                ),
        );
    if matches!(state.sync_state, SyncState::WaitingOAuth { .. }) {
        banner = banner.child(
            row()
                .key("onboarding-cancel-oauth")
                .role("button")
                .label("取消授权")
                .w_fit()
                .min_h(if mobile { 44.0 } else { 0.0 })
                .px(if mobile { 12.0 } else { 9.0 })
                .py(5.0)
                .radius(6.0)
                .fill(p.raised)
                .border(1.0, p.border)
                .hover(p.hover)
                .press_scale(0.97)
                .on_press(|s: &mut AppState| s.cancel_onboarding_oauth())
                .child(text("取消授权").font(type_::LABEL).color(p.text_secondary)),
        );
    }
    Some(banner)
}
