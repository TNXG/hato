//! Mobile (< 720 pt) reader: full-bleed reading surface, flat header with PGP badge, remote-image
//! privacy banner, collapsed history strip, attachments, and a slim single-row action bar.

use hato_domain::{Draft, MessageDetail, MessageId, PgpStatus};
use rune::tok::type_;
use rune::{Color, El, ScrollSpec, TextStyle, col, icon, row, text};

use crate::components::{divider, mobile_bare_icon};
use crate::model::{AppState, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons;
use crate::views::desktop::density::{Metrics, metrics};

/// Mobile reading surface; renders a quiet empty state when nothing is selected.
pub fn mobile_reader_view(state: &AppState, p: &ThemePalette) -> El {
    let root = col().key("mobile-reader").w_full().h_full().fill(p.reading).min_h(0.0);
    let Some(detail) = state.selected_message.as_ref() else {
        return root
            .child(row().key("mobile-reader-topbar").w_full().items_center().px(6.0).py(4.0).fill(p.reading)
                .child(mobile_bare_icon("mobile-reader-back", &icons::ARROW_LEFT, p)
                    .on_press(|s: &mut AppState| s.clear_selected_message())))
            .child(divider(p))
            .child(col().grow(1.0).min_h(0.0).center().gap(8.0)
                .child(icon(&icons::FILE_TEXT, 28.0).color(p.text_muted))
                .child(text("未选择邮件").font(type_::BODY).color(p.text_muted)));
    };
    let m = metrics(state);
    root.child(top_bar(detail, p))
        .child(divider(p))
        .child(surface(state, detail, &m, p).grow(1.0).min_h(0.0))
        .child(divider(p))
        .child(action_bar(detail, p))
}

fn top_bar(detail: &MessageDetail, p: &ThemePalette) -> El {
    let archive_id = detail.summary.id.clone();
    let delete_id = detail.summary.id.clone();
    row().key("mobile-reader-topbar").w_full().items_center().gap(2.0).px(6.0).py(4.0).fill(p.reading)
        .child(mobile_bare_icon("mobile-reader-back", &icons::ARROW_LEFT, p)
            .on_press(|s: &mut AppState| s.clear_selected_message()))
        .child(text(format!("{} 封", detail.summary.thread_count))
            .key("mobile-reader-thread-count").font(type_::LABEL).color(p.text_secondary).grow(1.0))
        .child(mobile_bare_icon("mobile-reader-archive", &icons::ARCHIVE, p).on_press(move |s: &mut AppState| {
            s.queue_effect(UiEffect::ArchiveMessage(archive_id.clone()));
            s.clear_selected_message();
        }))
        .child(mobile_bare_icon("mobile-reader-trash", &icons::TRASH, p).on_press(move |s: &mut AppState| {
            s.queue_effect(UiEffect::DeleteMessage(delete_id.clone()));
            s.clear_selected_message();
        }))
        .child(mobile_bare_icon("mobile-reader-more", &icons::MORE, p).on_press(|s: &mut AppState| {
            if s.selected_message.as_ref().is_some_and(|d| d.quoted_history_count > 0) {
                s.quotes_expanded = !s.quotes_expanded;
            } else {
                s.open_command_palette();
            }
        }))
}

fn surface(
    state: &AppState,
    detail: &MessageDetail,
    m: &Metrics,
    p: &ThemePalette,
) -> El {
    let mut body = col().key("mobile-reader-surface").w_full()
        .gap(m.mobile_reader_gap).px(m.mobile_reader_px).py(m.mobile_reader_py)
        .fill(p.reading).scroll(ScrollSpec::default());
    if detail.quoted_history_count > 0 {
        body = body.child(history_strip(state, detail, m, p));
    }
    body = body.child(header(detail, m, p));
    if detail.blocked_remote_images > 0 {
        body = body.child(remote_banner(state, detail.blocked_remote_images, m, p));
    }
    body = body.child(text(detail.reader_text().to_owned()).key("mobile-reader-body")
        .w_full().font(type_::BODY).color(p.text_primary).wrap());
    if !detail.attachments.is_empty() {
        body = body.child(attachments(detail, p));
    }
    body
}

fn history_strip(
    state: &AppState,
    detail: &MessageDetail,
    m: &Metrics,
    p: &ThemePalette,
) -> El {
    let expanded = state.quotes_expanded;
    let count = detail.quoted_history_count;
    let glyph = if expanded { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let pad_y = if m.compact { 6.0 } else { 8.0 };
    let mut strip = col().key("mobile-history-strip").w_full().gap(6.0).px(10.0).py(pad_y)
        .radius(8.0).fill(p.input).border(1.0, p.divider).hover(p.hover)
        .on_press(|s: &mut AppState| s.quotes_expanded = !s.quotes_expanded)
        .child(row().w_full().items_center().gap(8.0)
            .child(icon(glyph, 14.0).color(p.text_muted))
            .child(text(format!("{count} 封历史邮件")).font(type_::LABEL)
                .color(p.text_secondary).grow(1.0)));
    if expanded
        && let Some(preview) = detail.quoted_preview.as_deref().filter(|p| !p.trim().is_empty())
    {
        strip = strip.child(text(preview.to_owned()).font(type_::BODY)
            .color(p.text_secondary).wrap());
    }
    strip
}

fn header(detail: &MessageDetail, m: &Metrics, p: &ThemePalette) -> El {
    let summary = &detail.summary;
    let mut meta = row().items_center().gap(8.0)
        .child(text(summary.from.short_label().to_owned()).font(type_::TITLE)
            .color(p.text_primary).grow(1.0).single_line())
        .child(text(summary.display_time.clone()).font(type_::LABEL).color(p.text_muted));
    if summary.is_starred {
        meta = meta.child(icon(&icons::STAR, 14.0).color(p.warning));
    }
    let subject = if m.compact { 15.0 } else { 17.0 };
    let mut head = col().key("mobile-reader-header").w_full().gap(m.mobile_head_gap)
        .child(
            text(summary.subject.clone())
                .font(TextStyle::new(subject, 600.0))
                .color(p.text_primary)
                .w_full()
                .wrap(),
        )
        .child(meta);
    if let Some(badge) = pgp_badge(&summary.pgp, p) {
        head = head.child(badge);
    }
    head
}

fn pgp_badge(pgp: &PgpStatus, p: &ThemePalette) -> Option<El> {
    let (glyph, label, tone) = match pgp {
        PgpStatus::None => return None,
        PgpStatus::Verified { .. } => (&icons::SHIELD_CHECK, "已签名验证", p.success),
        PgpStatus::Unverified => (&icons::SHIELD_CHECK, "签名未验证", p.warning),
        PgpStatus::Encrypted => (&icons::LOCK, "已加密", p.accent),
    };
    Some(row().key("mobile-pgp-badge").label(label).w_fit().items_center().gap(5.0)
        .px(7.0).py(3.0).radius(6.0).fill(tone.alpha(0.12)).border(1.0, tone.alpha(0.30))
        .child(icon(glyph, 13.0).color(tone))
        .child(text(label).font(type_::LABEL).color(tone)))
}

fn remote_banner(state: &AppState, blocked: u32, m: &Metrics, p: &ThemePalette) -> El {
    let shown = state.show_remote_images;
    let label = if shown { format!("已显示 {blocked} 张远程图片") } else { format!("已阻止 {blocked} 张远程图片") };
    let pad_y = if m.compact { 6.0 } else { 8.0 };
    row().key("mobile-remote-banner").w_full().items_center().gap(8.0).px(10.0).py(pad_y)
        .radius(8.0).fill(p.input).border(1.0, p.border)
        .child(icon(&icons::IMAGE_OFF, 16.0).color(p.text_secondary))
        .child(text(label).font(type_::LABEL).color(p.text_secondary).grow(1.0).single_line())
        .child(text(if shown { "隐藏" } else { "显示图片" }).key("mobile-remote-toggle")
            .role("button").font(type_::LABEL).color(p.accent).px(6.0).py(4.0).radius(6.0)
            .hover(p.hover).on_press(|s: &mut AppState| s.show_remote_images = !s.show_remote_images))
}

fn attachments(detail: &MessageDetail, p: &ThemePalette) -> El {
    let mut list = col().key("mobile-reader-attachments").w_full().gap(6.0)
        .child(row().items_center().gap(6.0)
            .child(icon(&icons::PAPERCLIP, 14.0).color(p.text_secondary))
            .child(text("附件").font(type_::LABEL).color(p.text_secondary)));
    for attachment in &detail.attachments {
        list = list.child(row().key(format!("mobile-attachment-{}", attachment.id)).w_full()
            .items_center().gap(8.0).px(10.0).py(8.0).radius(6.0).fill(p.input)
            .border(1.0, p.divider)
            .child(col().grow(1.0).min_w(0.0).gap(1.0)
                .child(text(attachment.filename.clone()).font(type_::LABEL)
                    .color(p.text_primary).single_line())
                .child(text(format_size(attachment.size_bytes)).font(type_::LABEL)
                    .color(p.text_muted)))
            .child(icon(&icons::DOWNLOAD, 15.0).color(p.text_muted)));
    }
    list
}

fn action_bar(detail: &MessageDetail, p: &ThemePalette) -> El {
    let quoted = format!("On {}, {} wrote:\n{}", detail.summary.display_time,
        detail.summary.from.short_label(), detail.reader_text());
    let reply_quote = quoted.clone();
    let reply_all_quote = quoted.clone();
    let forward_quote = quoted;
    let star_id = detail.summary.id.clone();
    let star_tone = if detail.summary.is_starred { p.warning } else { p.text_secondary };
    row().key("mobile-reader-action-bar").w_full().items_center().justify_between()
        .px(8.0).py(4.0).fill(p.reading)
        .child(action_button("mobile-action-reply", &icons::REPLY, "回复", p.text_secondary, p,
            move |s: &mut AppState| s.open_reply_for_selected(false, reply_quote.clone())))
        .child(action_button("mobile-action-reply-all", &icons::REPLY_ALL, "全回", p.text_secondary, p,
            move |s: &mut AppState| s.open_reply_for_selected(true, reply_all_quote.clone())))
        .child(action_button("mobile-action-forward", &icons::FORWARD, "转发", p.text_secondary, p,
            move |s: &mut AppState| start_forward(s, forward_quote.clone())))
        .child(action_button("mobile-action-star", &icons::STAR, "星标", star_tone, p,
            move |s: &mut AppState| toggle_star(s, &star_id.clone())))
}

fn action_button(
    key: &'static str, glyph: &'static rune::Icon, label: &'static str, tone: Color,
    p: &ThemePalette, on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row().key(key).role("button").label(label).grow(1.0).w_fit().items_center().justify_center()
        .h(44.0).gap(6.0).py(7.0).radius(8.0).hover(p.hover).press(p.selected)
        .child(icon(glyph, 16.0).color(tone))
        .child(text(label).font(type_::LABEL).color(tone))
        .on_press(on_press)
}

fn start_forward(s: &mut AppState, quoted: String) {
    let Some(detail) = s.selected_message.as_ref() else { return };
    let summary = detail.summary.clone();
    let subject = if summary.subject.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("fwd:")) {
        summary.subject.clone()
    } else {
        format!("Fwd: {}", summary.subject)
    };
    let draft = Draft {
        id: format!("draft-fwd-{}", summary.id), account_id: summary.account_id.clone(),
        in_reply_to: None, to: Vec::new(), cc: Vec::new(), bcc: Vec::new(), subject,
        body_markdown: String::new(), quoted_original: Some(quoted),
        pgp_encrypt: false, pgp_sign: false, attachments: Vec::new(),
    };
    s.open_compose(draft);
}

fn toggle_star(s: &mut AppState, id: &MessageId) {
    let starred = s.messages.iter().find(|m| &m.id == id).map(|m| !m.is_starred)
        .or_else(|| s.selected_message.as_ref().filter(|d| &d.summary.id == id)
            .map(|d| !d.summary.is_starred))
        .unwrap_or(true);
    for m in s.messages.iter_mut().filter(|m| &m.id == id) {
        m.is_starred = starred;
    }
    if let Some(d) = s.selected_message.as_mut().filter(|d| &d.summary.id == id) {
        d.summary.is_starred = starred;
    }
    s.queue_effect(UiEffect::ToggleStar(id.clone()));
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
