//! Z3 reading-first pane: flat header with PGP badge, amber remote-image banner, generous body
//! whitespace, collapsible quoted history, and attachments. No inline reply box.

use hato_domain::{Draft, MessageDetail, PgpStatus};
use rune::tok::type_;
use rune::{El, Icon, ScrollSpec, TextStyle, col, el, icon, row, text};

use super::density::{Metrics, metrics};
use crate::components::{desktop_icon_button, divider, hover_tooltip};
use crate::model::{AppState, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons;

/// Z3 reading pane for the selected message, or a quiet placeholder when nothing is open.
pub fn reader_view(state: &AppState, p: &ThemePalette) -> El {
    let m = metrics(state);
    let root = col()
        .key("reader-pane")
        .grow(1.0).h_full().min_w(0.0).min_h(0.0)
        .fill(p.reading);
    let Some(detail) = state.selected_message.as_ref() else {
        return root.center().gap(8.0)
            .child(icon(&icons::INBOX, 26.0).color(p.text_muted))
            .child(text("选择一封邮件开始阅读").font(type_::BODY).color(p.text_muted));
    };
    let mut pane = root.child(toolbar(detail, &m, p)).child(header(detail, &m, p));
    if let Some(banner) = privacy_banner(state, detail, &m, p) {
        pane = pane.child(banner);
    }
    pane.child(body(state, detail, &m, p))
}

fn toolbar(detail: &MessageDetail, m: &Metrics, p: &ThemePalette) -> El {
    let id = detail.summary.id.clone();
    let quoted = detail.reader_text().to_owned();
    let reply_quoted = quoted.clone();
    let reply_all_quoted = quoted;
    let forward = forward_draft(detail);
    let reply = labeled_button("reader-reply", &icons::REPLY, "回复", m, p,
        move |s: &mut AppState| s.open_reply_for_selected(false, reply_quoted.clone()));
    let reply_all = labeled_button("reader-reply-all", &icons::REPLY_ALL, "全部回复", m, p,
        move |s: &mut AppState| s.open_reply_for_selected(true, reply_all_quoted.clone()));
    let fwd = labeled_button("reader-forward", &icons::FORWARD, "转发", m, p,
        move |s: &mut AppState| s.open_compose(forward.clone()));
    let star_id = id.clone();
    let star = desktop_icon_button("reader-star", &icons::STAR, p)
        .on_press(move |s: &mut AppState| s.queue_effect(UiEffect::ToggleStar(star_id.clone())));
    let star = hover_tooltip(star, "reader-star", "星标", Some("S"));
    let archive_id = id.clone();
    let archive = desktop_icon_button("reader-archive", &icons::ARCHIVE, p)
        .on_press(move |s: &mut AppState| s.queue_effect(UiEffect::ArchiveMessage(archive_id.clone())));
    let archive = hover_tooltip(archive, "reader-archive", "归档", Some("E"));
    let trash_id = id;
    let trash = desktop_icon_button("reader-trash", &icons::TRASH, p)
        .on_press(move |s: &mut AppState| s.queue_effect(UiEffect::DeleteMessage(trash_id.clone())));
    let trash = hover_tooltip(trash, "reader-trash", "删除", Some("#"));
    let pad_x = if m.compact { 12.0 } else { 16.0 };
    col().key("reader-toolbar").w_full()
        .child(
            row().w_full().px(pad_x).py(m.toolbar_py).items_center().gap(6.0)
                .child(reply).child(reply_all).child(fwd)
                .child(el().grow(1.0))
                .child(star).child(archive).child(trash),
        )
        .child(divider(p))
}

fn labeled_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    m: &Metrics,
    p: &ThemePalette,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .help(label)
        .w_fit()
        .h(m.toolbar_btn_h)
        .items_center()
        .gap(4.0)
        .px(m.toolbar_btn_px)
        .radius(8.0)
        .fill(p.raised)
        .border(1.0, p.border)
        .hover(p.hover)
        .press(p.selected)
        .on_press(on_press)
        .child(icon(glyph, 14.0).color(p.text_secondary))
        .child(text(label).font(type_::LABEL).color(p.text_primary))
}

fn forward_draft(detail: &MessageDetail) -> Draft {
    let summary = &detail.summary;
    let trimmed = summary.subject.trim_start();
    let subject = if trimmed.get(..4).is_some_and(|prefix| prefix.eq_ignore_ascii_case("fwd:")) {
        summary.subject.clone()
    } else {
        format!("Fwd: {}", summary.subject)
    };
    Draft {
        id: format!("draft-fwd-{}", summary.id),
        account_id: summary.account_id.clone(),
        in_reply_to: None,
        to: Vec::new(), cc: Vec::new(), bcc: Vec::new(),
        subject,
        body_markdown: String::new(),
        quoted_original: Some(detail.reader_text().to_owned()),
        pgp_encrypt: summary.pgp.is_encrypted(),
        pgp_sign: false,
        attachments: Vec::new(),
    }
}

fn header(detail: &MessageDetail, m: &Metrics, p: &ThemePalette) -> El {
    let summary = &detail.summary;
    let mut subject_row = row().key("reader-subject-row").w_full().gap(8.0).items_start()
        .child(
            text(summary.subject.clone())
                .font(TextStyle::new(m.subject_size, 600.0))
                .color(p.text_primary)
                .grow(1.0)
                .wrap(),
        );
    if let Some(badge) = pgp_badge(&summary.pgp, p) {
        subject_row = subject_row.child(badge);
    }
    let mut who = col().grow(1.0).min_w(0.0).gap(2.0)
        .child(text(summary.from.to_string()).font(type_::LABEL).color(p.text_secondary).truncate());
    if !summary.to.is_empty() {
        let to = summary.to.iter().map(|a| a.short_label().to_owned()).collect::<Vec<_>>().join(", ");
        let line = if summary.cc.is_empty() {
            format!("收件人：{to}")
        } else {
            let cc = summary.cc.iter().map(|a| a.short_label().to_owned()).collect::<Vec<_>>().join(", ");
            format!("收件人：{to}；抄送：{cc}")
        };
        who = who.child(text(line).font(type_::LABEL).color(p.text_muted).truncate());
    }
    let meta = row().w_full().items_center().gap(10.0)
        .child(sender_avatar(summary, m, p))
        .child(who)
        .child(text(summary.display_time.clone()).font(type_::LABEL).color(p.text_muted));
    col().key("reader-header").w_full().px(m.head_px).pt(m.head_pt).pb(m.head_pb).gap(m.head_gap)
        .child(subject_row)
        .child(meta)
}

fn sender_avatar(
    summary: &hato_domain::MessageSummary,
    m: &Metrics,
    p: &ThemePalette,
) -> El {
    let initial = summary.from.name.as_deref()
        .and_then(|name| name.trim().chars().next())
        .or_else(|| summary.from.address.chars().next())
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned());
    el().key("reader-avatar").size(m.avatar, m.avatar).center().radius(m.avatar / 2.0)
        .fill(p.accent.alpha(0.16)).border(1.0, p.accent.alpha(0.32))
        .child(text(initial).font(type_::TITLE).color(p.accent))
}

fn pgp_badge(pgp: &PgpStatus, p: &ThemePalette) -> Option<El> {
    let (glyph, label, color) = match pgp {
        PgpStatus::None => return None,
        PgpStatus::Verified { .. } => {
            (&icons::SHIELD_CHECK, "PGP 签名已验证".to_owned(), p.success)
        }
        PgpStatus::Unverified => (&icons::SHIELD_CHECK, "PGP 未验证".to_owned(), p.warning),
        PgpStatus::Encrypted => (&icons::LOCK, "PGP 已加密".to_owned(), p.accent),
    };
    Some(
        row().key("reader-pgp").label(label.clone()).w_fit().gap(4.0).items_center().px(7.0).py(2.0).radius(6.0)
            .fill(color.alpha(0.12)).border(1.0, color.alpha(0.32))
            .child(icon(glyph, 13.0).color(color))
            .child(text(label).font(type_::LABEL).color(color)),
    )
}

fn privacy_banner(
    state: &AppState,
    detail: &MessageDetail,
    m: &Metrics,
    p: &ThemePalette,
) -> Option<El> {
    if detail.blocked_remote_images == 0 || state.show_remote_images {
        return None;
    }
    let count = detail.blocked_remote_images;
    let action = row().key("reader-show-images").role("button").label("显示图片")
        .w_fit().px(8.0).py(3.0).radius(6.0)
        .fill(p.warning.alpha(0.18)).border(1.0, p.warning.alpha(0.42))
        .hover(p.warning.alpha(0.28)).press(p.warning.alpha(0.36))
        .on_press(|s: &mut AppState| s.show_remote_images = true)
        .child(text("显示图片").font(type_::LABEL).color(p.text_primary));
    let pad_y = if m.compact { 6.0 } else { 8.0 };
    Some(
        row().key("reader-privacy-banner").w_full().items_center().gap(8.0).px(m.head_px).py(pad_y)
            .child(
                row().w_full().items_center().gap(8.0).px(10.0).py(pad_y - 1.0).radius(8.0)
                    .fill(p.warning.alpha(0.12)).border(1.0, p.warning.alpha(0.38))
                    .child(icon(&icons::IMAGE_OFF, 15.0).color(p.warning))
                    .child(text(format!("已拦截 {count} 张远程图片以保护隐私"))
                        .font(type_::LABEL).color(p.text_primary).grow(1.0).truncate())
                    .child(action),
            ),
    )
}

fn body(state: &AppState, detail: &MessageDetail, m: &Metrics, p: &ThemePalette) -> El {
    let style = TextStyle::new(13.5, 400.0).lh(m.body_lh);
    let mut content = col().key("reader-content").w_full()
        .px(m.body_px).pt(m.body_pt).pb(m.body_pb).gap(m.body_gap);
    for paragraph in detail.reader_text().split("\n\n").filter(|block| !block.trim().is_empty()) {
        content = content.child(
            text(paragraph.trim().to_owned()).font(style).color(p.text_primary).wrap(),
        );
    }
    if detail.quoted_history_count > 0 || detail.quoted_preview.is_some() {
        let mut quotes = col().key("reader-quotes").w_full()
            .gap(if m.compact { 4.0 } else { 6.0 }).pt(if m.compact { 2.0 } else { 6.0 });
        let count = detail.quoted_history_count;
        let expanded = state.quotes_expanded;
        let glyph = if expanded { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
        let label = if expanded {
            "收起引用内容".to_owned()
        } else if count > 0 {
            format!("显示引用内容 ({count})")
        } else {
            "显示引用内容".to_owned()
        };
        let toggle = row().key("reader-quotes-toggle").role("button").label(label.clone())
            .w_fit().gap(6.0).items_center().px(8.0).py(5.0).radius(6.0)
            .hover(p.hover).press(p.selected)
            .on_press(|s: &mut AppState| s.quotes_expanded = !s.quotes_expanded)
            .child(icon(glyph, 14.0).color(p.text_secondary))
            .child(text(label).font(type_::LABEL).color(p.text_secondary));
        quotes = quotes.child(toggle);
        if expanded
            && let Some(preview) = &detail.quoted_preview
        {
            quotes = quotes.child(
                row().key("reader-quotes-body").w_full().px(12.0).py(8.0).radius(6.0)
                    .fill(p.sidebar).border(1.0, p.divider)
                    .child(text(preview.clone()).font(type_::LABEL).color(p.text_secondary).wrap()),
            );
        }
        content = content.child(quotes);
    }
    if !detail.attachments.is_empty() {
        let mut attachments = col().key("reader-attachments").w_full()
            .gap(if m.compact { 4.0 } else { 6.0 }).pt(if m.compact { 4.0 } else { 8.0 })
            .child(divider(p))
            .child(
                row().w_full().pt(6.0).items_center().gap(6.0)
                    .child(icon(&icons::PAPERCLIP, 14.0).color(p.text_secondary))
                    .child(text(format!("附件 ({})", detail.attachments.len()))
                        .font(type_::TITLE).color(p.text_primary)),
            );
        let item_py = if m.compact { 5.0 } else { 8.0 };
        for attachment in &detail.attachments {
            attachments = attachments.child(
                row().key(format!("reader-attachment-{}", attachment.id))
                    .role("listitem").label(attachment.filename.clone())
                    .w_full().items_center().gap(8.0).px(10.0).py(item_py).radius(6.0)
                    .fill(p.raised).border(1.0, p.border)
                    .child(icon(&icons::PAPERCLIP, 14.0).color(p.text_secondary))
                    .child(text(attachment.filename.clone()).font(type_::BODY)
                        .color(p.text_primary).grow(1.0).truncate())
                    .child(text(format_size(attachment.size_bytes)).font(type_::LABEL)
                        .color(p.text_muted))
                    .child(text(attachment.mime_type.clone()).font(type_::LABEL)
                        .color(p.text_muted).truncate()),
            );
        }
        content = content.child(attachments);
    }
    col().key("reader-scroll").grow(1.0).min_h(0.0).w_full()
        .scroll(ScrollSpec::default())
        .child(content)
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
