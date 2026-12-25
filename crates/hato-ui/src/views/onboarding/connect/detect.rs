//! Email detection row and manual provider picker for the connect form.
use hato_domain::ProviderPresetId;
use rune::tok::type_;
use rune::{El, TextStyle, Tx, col, el, row, text};

use super::super::widgets;
use crate::model::AppState;
use crate::model::onboarding::{
    detect_preset_for_email, email_domain, preset_defaults, preset_monogram,
};
use crate::theme::ThemePalette;

pub(super) fn email_field(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let kit = crate::theme::kit(state.settings.theme);
    let form = &state.onboarding;
    let input = widgets::field(
        &kit,
        p,
        "邮箱地址",
        "onboarding-email",
        &form.email,
        "请输入邮箱地址",
        false,
        mobile,
        |s: &mut AppState| &mut s.onboarding.email,
        Some(email_changed),
    );
    let mut group = col().w_full().gap(6.0).child(input);
    if let Some(message) = form.email_error() {
        group = group.child(
            row()
                .key("onboarding-email-error")
                .role("alert")
                .label(message)
                .w_full()
                .child(text(message).font(type_::LABEL).color(p.danger)),
        );
    }
    group
}

fn email_changed(state: &mut AppState, _tx: &mut Tx) {
    state.on_onboarding_email_changed();
}

pub(super) fn detect_row(state: &AppState, p: &ThemePalette) -> El {
    let form = &state.onboarding;
    let email = form.email.text.trim();
    let detected = detect_preset_for_email(email);
    let current = preset_defaults(form.preset).label;
    let (key, message, restore) = match (detected, form.preset) {
        (Some(preset), current_preset) if preset == current_preset => (
            "onboarding-email-match",
            format!("已识别为 {}", preset_defaults(preset).label),
            None,
        ),
        (Some(preset), _) => (
            "onboarding-email-match",
            format!("已选择 {current}"),
            Some(preset),
        ),
        (None, ProviderPresetId::Custom) => {
            let domain = email_domain(email).unwrap_or("该地址");
            (
                "onboarding-email-unknown",
                format!("未识别 {domain}，请填写服务器信息"),
                None,
            )
        }
        (None, _) => (
            "onboarding-email-match",
            format!("已选择 {current}"),
            None,
        ),
    };
    let mut line = row()
        .key(key)
        .w_full()
        .items_center()
        .gap(8.0)
        .flex_wrap()
        .child(
            text(message)
                .font(type_::LABEL)
                .color(p.text_secondary)
                .wrap(),
        )
        .child(
            link("onboarding-provider-change", "不是这个？", p)
                .on_press(|s: &mut AppState| s.toggle_onboarding_provider_picker()),
        );
    if let Some(restore) = restore {
        line = line.child(
            link("onboarding-provider-restore", "恢复自动识别", p)
                .on_press(move |s: &mut AppState| s.apply_onboarding_preset(restore)),
        );
    }
    line
}

pub(super) fn picker(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let mut panel = col()
        .key("onboarding-provider-picker")
        .w_full()
        .gap(6.0)
        .px(10.0)
        .py(10.0)
        .radius(8.0)
        .fill(p.sidebar)
        .border(1.0, p.border)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    text("选择邮箱服务商")
                        .font(type_::LABEL)
                        .color(p.text_muted)
                        .grow(1.0),
                )
                .child(
                    link("onboarding-provider-picker-close", "取消", p).on_press(
                        |s: &mut AppState| s.close_onboarding_provider_picker(),
                    ),
                ),
        );
    for chunk in ProviderPresetId::ALL.chunks(2) {
        let mut line = row().w_full().gap(6.0).items_stretch();
        for &preset in chunk {
            line = line.child(option(state, p, preset, mobile));
        }
        if chunk.len() == 1 {
            line = line.child(el().grow(1.0).min_w(0.0));
        }
        panel = panel.child(line);
    }
    panel
}

fn option(state: &AppState, p: &ThemePalette, preset: ProviderPresetId, mobile: bool) -> El {
    let active = state.onboarding.preset == preset;
    let label = preset_defaults(preset).label;
    row()
        .key(format!("onboarding-provider-option-{}", preset.as_str()))
        .role("radio")
        .label(label)
        .checked(active)
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .gap(7.0)
        .min_h(if mobile { 44.0 } else { 0.0 })
        .px(8.0)
        .py(7.0)
        .radius(7.0)
        .fill(if active { p.selected } else { p.raised })
        .border(1.0, if active { p.accent } else { p.border })
        .hover(p.hover)
        .press(p.selected)
        .press_scale(0.98)
        .on_press(move |s: &mut AppState| s.apply_onboarding_preset(preset))
        .child(provider_badge(preset, p))
        .child(
            text(label)
                .font(type_::LABEL)
                .color(p.text_primary)
                .truncate(),
        )
}

fn provider_badge(preset: ProviderPresetId, p: &ThemePalette) -> El {
    row()
        .size(30.0, 30.0)
        .center()
        .shrink()
        .radius(8.0)
        .fill(p.sidebar)
        .border(1.0, p.border)
        .child(
            text(preset_monogram(preset))
                .font(TextStyle::new(13.0, 600.0))
                .color(p.accent),
        )
}

fn link(key: &'static str, label: &'static str, p: &ThemePalette) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .w_fit()
        .items_center()
        .px(3.0)
        .py(2.0)
        .radius(5.0)
        .hover(p.hover)
        .press(p.selected)
        .press_scale(0.97)
        .child(text(label).font(type_::LABEL).color(p.text_muted))
}

