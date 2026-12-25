//! Connected state shown after a real login succeeds; no secrets or form remain.
use rune::tok::type_;
use rune::{El, TextStyle, col, el, icon, row, text};

use super::super::widgets;
use super::status;
use crate::model::AppState;
use crate::model::onboarding::preset_defaults;
use crate::theme::ThemePalette;
use crate::theme::icons;

pub(super) fn panel(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let email = state.onboarding.email.text.trim().to_owned();
    let provider = preset_defaults(state.onboarding.preset).label;
    let (title, detail, tone) = status::connected_status(state);
    let px = if mobile { 20.0 } else { 32.0 };
    let subtitle = match tone {
        status::Tone::Error => "账号已添加，可先进入收件箱，稍后再重试同步。",
        status::Tone::Busy => "账号已添加，正在后台拉取你的邮件。",
        _ => "账号已准备就绪，现在就可以开始收发邮件。",
    };
    col()
        .key("onboarding-connected")
        .w_full()
        .max_w(440.0)
        .items_center()
        .gap(20.0)
        .px(px)
        .py(if mobile { 32.0 } else { 36.0 })
        .child(
            row()
                .size(56.0, 56.0)
                .center()
                .shrink()
                .radius(28.0)
                .fill(p.success.alpha(0.12))
                .border(1.0, p.success.alpha(0.28))
                .child(icon(&icons::CHECK, 26.0).color(p.success)),
        )
        .child(
            col()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    text("邮箱已连接")
                        .font(TextStyle::new(22.0, 600.0))
                        .color(p.text_primary),
                )
                .child(
                    text(subtitle)
                        .font(type_::BODY)
                        .color(p.text_secondary)
                        .wrap(),
                ),
        )
        .child(account_status_card(
            state,
            &email,
            provider,
            &title,
            &detail,
            tone,
            p,
        ))
        .child(
            row()
                .key("onboarding-connected-actions")
                .w_full()
                .child(
                    row()
                        .key("onboarding-enter-mail")
                        .role("button")
                        .label("进入收件箱")
                        .w_full()
                        .h(if mobile { 44.0 } else { 42.0 })
                        .items_center()
                        .justify_center()
                        .gap(6.0)
                        .px(18.0)
                        .radius(9.0)
                        .fill(p.text_primary)
                        .hover(p.text_primary.alpha(0.86))
                        .press(p.text_primary.alpha(0.74))
                        .press_scale(0.98)
                        .on_press(|s: &mut AppState| s.open_mail())
                        .child(text("进入收件箱").font(type_::TITLE).color(p.list))
                        .child(icon(&icons::CHEVRON_RIGHT, 15.0).color(p.list)),
                ),
        )
}

fn account_status_card(
    state: &AppState,
    email: &str,
    provider: &'static str,
    title: &str,
    detail: &str,
    tone: status::Tone,
    p: &ThemePalette,
) -> El {
    let color = status::tone_color(tone, p);
    let account_row = row()
        .w_full()
        .items_center()
        .gap(12.0)
        .child(widgets::provider_brand_badge(state.onboarding.preset, p))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(email.to_owned())
                        .font(TextStyle::new(14.5, 600.0))
                        .color(p.text_primary)
                        .w_full()
                        .min_w(0.0)
                        .wrap_anywhere(),
                )
                .child(text(provider).font(type_::LABEL).color(p.text_muted)),
        );

    let status_section = col()
        .key("onboarding-connected-status")
        .role("status")
        .label(title.to_owned())
        .w_full()
        .gap(5.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(7.0)
                .child(el_dot(color))
                .child(
                    text(title.to_owned())
                        .font(type_::TITLE)
                        .color(color)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap_anywhere(),
                ),
        )
        .child(
            text(detail.to_owned())
                .key("onboarding-connected-detail")
                .font(type_::LABEL)
                .color(p.text_secondary)
                .w_full()
                .min_w(0.0)
                .wrap_anywhere(),
        );

    col()
        .w_full()
        .gap(14.0)
        .px(16.0)
        .py(16.0)
        .radius(12.0)
        .fill(p.sidebar)
        .border(1.0, p.border)
        .child(account_row)
        .child(el().w_full().h(1.0).fill(p.divider))
        .child(status_section)
}

fn el_dot(color: rune::Color) -> El {
    el().size(6.0, 6.0).shrink().radius(3.0).fill(color)
}
