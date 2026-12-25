//! Connect form: email first, then progressive credentials, servers, and actions.
use rune::tok::type_;
use rune::{El, TextStyle, Tx, col, icon, row, text};
use rune_kit::Kit;

use super::super::{server_fields, widgets};
use super::{actions, detect, preview};
use crate::model::AppState;
use crate::model::onboarding::credential_field;
use crate::theme::ThemePalette;
use crate::theme::icons;
use crate::theme::kit as theme_kit;

pub(super) fn panel(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    if state.sync_state.is_busy() {
        return super::busy::panel(state, p, mobile);
    }
    let px = if mobile { 16.0 } else { 32.0 };
    let body = col()
        .key("onboarding-connect-body")
        .w_full()
        .max_w(804.0)
        .gap(18.0)
        .px(px)
        .pt(if mobile { 16.0 } else { super::DESKTOP_TOP_PAD })
        .pb(if mobile { 24.0 } else { 26.0 })
        .child(heading(p));
    let form = &state.onboarding;
    let mut fields = col()
        .key("onboarding-connect-form")
        .w_full()
        .gap(14.0)
        .min_w(0.0)
        .child(detect::email_field(state, p, mobile));
    if form.shows_credentials() {
        fields = fields.child(detect::detect_row(state, p));
        if form.provider_picker_open {
            fields = fields.child(detect::picker(state, p, mobile));
        }
        if let Some(banner) = widgets::sync_banner(state, p, mobile) {
            fields = fields.child(banner);
        }
        fields = fields.child(credentials(state, p, mobile));
        fields = fields.child(widgets::auth_hint(state, p));
        if form.preset.is_custom() {
            let kit = theme_kit(state.settings.theme);
            fields = fields.child(server_fields::fields(&kit, p, state, mobile));
        }
        let kit = theme_kit(state.settings.theme);
        fields = fields.child(more_settings(&kit, state, p, mobile));
    } else if let Some(banner) = widgets::sync_banner(state, p, mobile) {
        fields = fields.child(banner);
    }
    if let Some(oauth) = widgets::oauth_section(p, mobile) {
        fields = fields.child(oauth);
    }
    let content = if mobile {
        body.child(fields)
    } else {
        body.child(
            row()
                .key("onboarding-connect-grid")
                .w_full()
                .items_start()
                .gap(48.0)
                .child(col().w(360.0).shrink().min_w(0.0).child(fields))
                .child(col().grow(1.0).min_w(0.0).child(preview::panel(state, p))),
        )
    };
    content.child(actions::bar(state, p, mobile))
}

pub(super) fn heading(p: &ThemePalette) -> El {
    col()
        .key("onboarding-connect-heading")
        .gap(4.0)
        .child(
            text("连接你的邮箱")
                .font(TextStyle::new(20.0, 600.0))
                .color(p.text_primary),
        )
        .child(
            text("填写邮箱地址，Hato 会自动匹配服务器设置。")
                .font(type_::BODY)
                .color(p.text_secondary)
                .wrap(),
        )
}

fn credentials(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let kit = theme_kit(state.settings.theme);
    let form = &state.onboarding;
    let (label, placeholder) = credential_field(form.preset);
    col()
        .key("onboarding-credentials")
        .w_full()
        .gap(12.0)
        .child(widgets::field(
            &kit,
            p,
            label,
            "onboarding-password",
            &form.password,
            placeholder,
            true,
            mobile,
            |s: &mut AppState| &mut s.onboarding.password,
            None,
        ))
}

fn more_settings(kit: &Kit, state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let open = state.onboarding.show_advanced;
    let label = if open { "收起设置" } else { "更多设置" };
    let toggle = row()
        .key("onboarding-advanced-toggle")
        .role("button")
        .label(label)
        .checked(open)
        .w_fit()
        .items_center()
        .gap(4.0)
        .px(2.0)
        .py(4.0)
        .min_h(if mobile { 44.0 } else { 0.0 })
        .radius(6.0)
        .hover(p.hover)
        .press(p.selected)
        .press_scale(0.98)
        .on_press(|s: &mut AppState, tx: &mut Tx| {
            tx.animated();
            s.onboarding.show_advanced = !s.onboarding.show_advanced;
        })
        .child(
            icon(
                if open {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                13.0,
            )
            .color(p.text_muted),
        )
        .child(text(label).font(type_::LABEL).color(p.text_secondary));
    let mut group = col()
        .key("onboarding-more-settings")
        .w_full()
        .gap(8.0)
        .child(toggle);
    if open {
        let mut panel = col()
            .key("onboarding-more-panel")
            .w_full()
            .gap(12.0)
            .pt(2.0)
            .child(widgets::field(
                kit,
                p,
                "发件人名称",
                "onboarding-display-name",
                &state.onboarding.display_name,
                "默认使用邮箱前缀",
                false,
                mobile,
                |s: &mut AppState| &mut s.onboarding.display_name,
                None,
            ));
        if !state.onboarding.preset.is_custom() {
            panel = panel.child(server_fields::fields(kit, p, state, mobile));
        }
        group = group.child(panel);
    }
    group
}
