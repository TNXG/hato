//! Composer header with real editable Rune inputs, quoted block, and attachment dock.

use hato_domain::{AttachmentMeta, Draft, EmailAddress};
use rune::tok::type_;
use rune::{El, TextEdit, col, el, icon, row, text};
use rune_kit::{Kit, TextInput};

use crate::model::AppState;
use crate::theme::ThemePalette;
use crate::theme::icons::PAPERCLIP;

/// From / To / Cc / Subject header backed by real `TextEdit` buffers.
pub(super) fn header(state: &AppState, draft: &Draft, p: &ThemePalette) -> El {
    let kit = crate::theme::kit(state.settings.theme);
    let sender = state.accounts.iter().find(|a| a.id == draft.account_id)
        .map(|a| format!("{} <{}>", a.display_name, a.email))
        .unwrap_or_else(|| "未选择发件账号".to_owned());
    let from_value = text(sender).font(type_::BODY).color(p.text_primary);
    let to = recipient_field(
        &kit, p, "compose-to-row", "to", "收件人", &draft.to,
        &state.compose_to, "compose-to-input", "添加收件人",
        |s: &mut AppState| &mut s.compose_to,
    );
    let cc = recipient_field(
        &kit, p, "compose-cc-row", "cc", "抄送", &draft.cc,
        &state.compose_cc, "compose-cc-input", "添加抄送",
        |s: &mut AppState| &mut s.compose_cc,
    );
    let subject_input = TextInput::new(&state.compose_subject)
        .placeholder("无主题")
        .label("主题")
        .width(None)
        .on_edit(|s: &mut AppState| &mut s.compose_subject)
        .on_change(|s: &mut AppState, _| s.sync_compose_from_inputs())
        .build(&kit)
        .key("compose-subject-input")
        .w_full()
        .min_w(0.0);
    col().key("compose-header").w_full().gap(2.0).px(20.0).py(6.0)
        .child(field_row("compose-from-row", "发件人", from_value, p))
        .child(to)
        .child(cc)
        .child(field_row("compose-subject-row", "主题", subject_input, p))
}

fn field_row(key: &'static str, label: &'static str, value: El, p: &ThemePalette) -> El {
    row().key(key).w_full().items_center().gap(12.0).py(6.0)
        .child(text(label).font(type_::LABEL).color(p.text_muted).w(56.0).shrink())
        .child(value.grow(1.0).min_w(0.0))
}

#[allow(clippy::too_many_arguments)]
fn recipient_field(
    kit: &Kit,
    p: &ThemePalette,
    key: &'static str,
    prefix: &'static str,
    label: &'static str,
    list: &[EmailAddress],
    edit: &TextEdit,
    input_key: &'static str,
    placeholder: &'static str,
    on_edit: impl for<'a> Fn(&'a mut AppState) -> &'a mut TextEdit + 'static,
) -> El {
    let input = TextInput::new(edit)
        .placeholder(placeholder)
        .label(label)
        .width(None)
        .on_edit(on_edit)
        .on_change(|s: &mut AppState, _| s.sync_compose_from_inputs())
        .build(kit)
        .key(input_key)
        .w_full()
        .min_w(0.0);
    let mut content = col().w_full().min_w(0.0).gap(4.0);
    if !list.is_empty() {
        let mut chips = row().w_full().items_center().gap(6.0).flex_wrap().min_w(0.0);
        for addr in list {
            chips = chips.child(recipient_chip(prefix, addr, p));
        }
        content = content.child(chips);
    }
    content = content.child(input);
    field_row(key, label, content, p)
}

fn recipient_chip(prefix: &'static str, addr: &EmailAddress, p: &ThemePalette) -> El {
    let label = match addr.name.as_deref() {
        Some(name) if !name.trim().is_empty() => format!("{name} <{}>", addr.address),
        _ => addr.address.clone(),
    };
    row().key(format!("{prefix}-chip-{}", addr.address)).label(label.clone())
        .w_fit().h(26.0).items_center().px(8.0).radius(6.0)
        .fill(p.input).border(1.0, p.border)
        .child(text(label).font(type_::LABEL).color(p.text_primary))
}

pub(super) fn quoted_block(quoted: &str, p: &ThemePalette) -> El {
    row().key("compose-quoted-original").w_full().gap(10.0).px(12.0).py(12.0)
        .radius(8.0).fill(p.input).border(1.0, p.border)
        .child(el().w(3.0).self_stretch().fill(p.accent).radius(2.0))
        .child(
            col().grow(1.0).min_w(0.0).gap(4.0)
                .child(text("引用的原文").font(type_::LABEL).color(p.text_muted))
                .child(text(quoted.to_owned()).font(type_::BODY).color(p.text_secondary).w_full()),
        )
}

pub(super) fn attachments_dock(attachments: &[AttachmentMeta], p: &ThemePalette) -> El {
    let mut dock = row().key("compose-attachments-dock").w_full().items_center().gap(8.0)
        .px(16.0).py(10.0).fill(p.list)
        .child(icon(&PAPERCLIP, 15.0).color(p.text_secondary))
        .child(text("附件").font(type_::LABEL).color(p.text_muted));
    if attachments.is_empty() {
        dock = dock.child(text("暂无附件").font(type_::LABEL).color(p.text_muted));
    }
    for (index, attachment) in attachments.iter().enumerate() {
        dock = dock.child(attachment_chip(index, attachment, p));
    }
    dock
}

fn attachment_chip(index: usize, attachment: &AttachmentMeta, p: &ThemePalette) -> El {
    row().key(format!("compose-attachment-{index}-{}", attachment.id))
        .label(attachment.filename.clone()).w_fit().h(28.0).items_center().gap(6.0)
        .px(9.0).radius(7.0).fill(p.raised).border(1.0, p.border)
        .child(text(attachment.filename.clone()).font(type_::LABEL).color(p.text_primary))
        .child(text(format_size(attachment.size_bytes)).font(type_::LABEL).color(p.text_muted))
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let value = bytes as f64;
    if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}
