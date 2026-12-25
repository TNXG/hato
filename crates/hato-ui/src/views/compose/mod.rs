//! Quoted-original composer tab, floating command palette overlay, and undo-send toast.

pub mod overlays;
mod parts;

pub use overlays::{command_palette_overlay, undo_send_toast};

use hato_domain::Draft;
use rune::tok::type_;
use rune::{Color, El, Icon, ScrollSpec, col, el, icon, row, text};
use rune_kit::TextArea;

use crate::components::{desktop_icon_button, divider, hover_tooltip};
use crate::model::{AppState, SettingsSection, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons::{COMMAND, FILE_TEXT, LOCK, SEND, SHIELD_CHECK, X};

/// Full composer tab for `draft`, honoring the active tonal palette.
pub fn composer_view(state: &AppState, draft: &Draft, p: &ThemePalette) -> El {
    col().key("composer-view").w_full().h_full().fill(p.reading).border(1.0, p.border)
        .child(workspace_tabs(draft, p))
        .child(toolbar(draft, p))
        .child(parts::header(state, draft, p))
        .child(divider(p))
        .child(format_bar(p))
        .child(divider(p))
        .child(body_view(state, draft, p))
        .child(divider(p))
        .child(parts::attachments_dock(&draft.attachments, p))
}

fn workspace_tabs(draft: &Draft, p: &ThemePalette) -> El {
    let compose_title = if draft.in_reply_to.is_some() { "回复" } else { "撰写" };
    let inbox = workspace_tab("ws-tab-inbox", "统一收件箱", false, p)
        .on_press(|s: &mut AppState| s.open_mail());
    let close = el().key("ws-tab-compose-close").role("button").label("关闭").size(20.0, 20.0)
        .center().radius(4.0).hover(p.hover).press(p.selected)
        .child(icon(&X, 12.0).color(p.text_secondary))
        .on_press(|s: &mut AppState| { s.close_compose(); });
    let compose = workspace_tab("ws-tab-compose", compose_title, true, p).child(close);
    let settings = workspace_tab("ws-tab-settings", "设置", false, p)
        .on_press(|s: &mut AppState| s.open_settings(SettingsSection::FilterRules));
    row().key("workspace-tabs").w_full().h(42.0).items_center().gap(4.0).px(8.0)
        .fill(p.sidebar).border(1.0, p.border)
        .child(inbox).child(compose).child(settings)
}

fn workspace_tab(key: &'static str, label: &'static str, active: bool, p: &ThemePalette) -> El {
    let ink = if active { p.text_primary } else { p.text_secondary };
    let edge = if active { p.border } else { Color::TRANSPARENT };
    row().key(key).role("tab").label(label).checked(active).w_fit().h(30.0)
        .items_center().gap(6.0).px(10.0).radius(7.0)
        .fill(if active { p.reading } else { Color::TRANSPARENT })
        .border(1.0, edge).hover(p.hover).press(p.selected)
        .child(text(label).font(type_::LABEL).color(ink))
}

fn toolbar(draft: &Draft, p: &ThemePalette) -> El {
    let send = action_button("compose-send", "发送", &SEND, "button", true, p)
        .on_press(|s: &mut AppState| {
            s.sync_compose_from_inputs();
            let Some(draft) = s.compose_draft().cloned() else { return };
            s.queue_effect(UiEffect::SendDraft(draft.clone()));
            s.queue_undo_send(draft);
        });
    let save = action_button("compose-save-draft", "存草稿", &FILE_TEXT, "button", false, p)
        .on_press(|s: &mut AppState| {
            s.sync_compose_from_inputs();
            if let Some(draft) = s.compose_draft().cloned() {
                s.queue_effect(UiEffect::SaveDraft(draft));
            }
        });
    let encrypt = action_button("compose-pgp-encrypt", "PGP 加密", &LOCK, "switch", draft.pgp_encrypt, p)
        .on_press(|s: &mut AppState| s.toggle_compose_pgp_encrypt());
    let sign = action_button("compose-pgp-sign", "PGP 签名", &SHIELD_CHECK, "switch", draft.pgp_sign, p)
        .on_press(|s: &mut AppState| s.toggle_compose_pgp_sign());
    let palette_trigger = hover_tooltip(
        desktop_icon_button("compose-cmdk-trigger", &COMMAND, p)
            .on_press(|s: &mut AppState| s.open_command_palette()),
        "compose-cmdk-trigger", "命令面板", Some("Cmd+K"),
    );
    row().key("compose-toolbar").w_full().items_center().gap(8.0).px(16.0).py(8.0)
        .child(send).child(save).child(el().grow(1.0))
        .child(encrypt).child(sign).child(palette_trigger)
}

fn action_button(
    key: &'static str, label: &'static str, glyph: &'static Icon,
    role: &'static str, active: bool, p: &ThemePalette,
) -> El {
    let primary = role == "button" && active;
    let (fill, edge, ink) = if primary {
        (p.accent, p.accent, p.accent_ink)
    } else if active {
        (p.selected, p.accent, p.text_primary)
    } else {
        (p.raised, p.border, p.text_primary)
    };
    let icon_ink = if primary { p.accent_ink } else if active { p.accent } else { p.text_secondary };
    row().key(key).role(role).label(label).checked(active).w_fit().h(32.0)
        .items_center().gap(6.0).px(12.0).radius(8.0).fill(fill).border(1.0, edge)
        .hover(p.hover).press(p.selected)
        .child(icon(glyph, 14.0).color(icon_ink))
        .child(text(label).font(type_::LABEL).color(ink))
}

fn format_bar(p: &ThemePalette) -> El {
    let tab = |key: &'static str, label: &'static str, active: bool| {
        let ink = if active { p.text_primary } else { p.text_secondary };
        let rule = if active { p.accent } else { Color::TRANSPARENT };
        col().key(key).role("tab").label(label).checked(active).gap(4.0).px(10.0).pt(4.0)
            .hover(p.hover)
            .child(text(label).font(type_::LABEL).color(ink))
            .child(el().h(2.0).w_full().radius(1.0).fill(rule))
    };
    row().key("compose-format-bar").w_full().items_center().gap(4.0).px(20.0).py(6.0)
        .child(tab("compose-format-markdown", "Markdown", true))
        .child(tab("compose-format-richtext", "富文本", false))
}

fn body_view(state: &AppState, draft: &Draft, p: &ThemePalette) -> El {
    let kit = crate::theme::kit(state.settings.theme);
    let editor = TextArea::new(&state.compose_body)
        .placeholder("写下正文…")
        .label("正文")
        .rows(8)
        .width(None)
        .return_inserts_newline(true)
        .on_edit(|s: &mut AppState| &mut s.compose_body)
        .on_change(|s: &mut AppState, _| s.sync_compose_from_inputs())
        .build(&kit)
        .key("compose-body-input")
        .w_full()
        .min_w(0.0);
    let mut content = col().key("compose-body-content").w_full().gap(14.0).px(20.0).py(14.0)
        .child(editor);
    if let Some(quoted) = draft.quoted_original.as_deref() {
        content = content.child(parts::quoted_block(quoted, p));
    }
    col().key("compose-body-scroll").w_full().grow(1.0).min_h(0.0)
        .scroll(ScrollSpec::default()).child(content)
}
