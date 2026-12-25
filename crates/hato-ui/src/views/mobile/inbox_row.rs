//! Mobile inbox message rows: unread dot, selection bar, density-aware spacing, and swipe tray.

use hato_domain::MessageSummary;
use rune::tok::type_;
use rune::{Color, El, col, el, icon, row, text};

use crate::components::divider;
use crate::model::{AppState, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons;
use crate::views::desktop::density::Metrics;

pub(super) fn message_item(
    state: &AppState,
    message: &MessageSummary,
    m: &Metrics,
    p: &ThemePalette,
) -> El {
    let id = message.id.clone();
    if state.swiped_row.as_ref() == Some(&message.id) {
        return swipe_trough(message, m, p);
    }
    let unread = message.is_unread();
    let selected = state.selected_message.as_ref()
        .is_some_and(|detail| detail.summary.id == message.id);
    let ink = if unread { p.text_primary } else { p.text_secondary };
    let mut sender_row = row().w_full().min_w(0.0).items_center().gap(6.0)
        .child(
            text(message.from.short_label().to_owned())
                .font(if unread { type_::TITLE } else { type_::BODY })
                .color(ink)
                .grow(1.0)
                .truncate(),
        );
    if message.is_starred {
        sender_row = sender_row.child(icon(&icons::STAR, 13.0).color(p.warning));
    }
    if message.has_attachments {
        sender_row = sender_row.child(icon(&icons::PAPERCLIP, 13.0).color(p.text_muted));
    }
    sender_row = sender_row.child(
        text(message.display_time.clone())
            .font(type_::LABEL)
            .color(p.text_muted),
    );

    let mut subject_row = row().w_full().min_w(0.0).items_center().gap(6.0).child(
        text(message.subject.clone())
            .font(if unread { type_::TITLE } else { type_::BODY })
            .color(ink)
            .grow(1.0)
            .truncate(),
    );
    if message.is_threaded() {
        subject_row = subject_row
            .child(text(format!("{} 封", message.thread_count)).font(type_::LABEL).color(p.text_muted));
    }

    let mut content = col().grow(1.0).min_w(0.0).gap(m.mobile_row_gap)
        .py(m.mobile_row_py).pr(m.mobile_pad_x)
        .child(sender_row)
        .child(subject_row);
    if m.show_snippet && !message.snippet.trim().is_empty() {
        content = content.child(
            text(message.snippet.clone())
                .key(format!("mobile-snippet-{}", message.id))
                .font(type_::LABEL)
                .color(p.text_muted)
                .w_full()
                .min_w(0.0)
                .truncate(),
        );
    }

    let marker = if selected { p.accent } else { Color::TRANSPARENT };
    let dot = if unread {
        el().key(format!("mobile-unread-dot-{}", message.id))
            .size(5.0, 5.0).shrink()
            .radius(m.dot_radius)
            .fill(p.unread_dot)
    } else {
        el().size(5.0, 5.0).shrink()
    };
    let gutter = if m.compact { 12.0 } else { 14.0 };
    let dot_top = if m.compact { 11.0 } else { 15.0 };
    let row_el = row()
        .key(format!("mobile-row-{}", message.id))
        .role("button")
        .label(message.subject.clone())
        .w_full()
        .min_w(0.0)
        .items_stretch()
        .fill(if selected { p.selected } else { Color::TRANSPARENT })
        .hover(p.hover)
        .press(p.selected)
        .on_press(move |s: &mut AppState| {
            s.clear_swiped_row();
            s.queue_effect(UiEffect::SelectMessage(id.clone()));
        })
        .child(el().key(format!("mobile-row-bar-{}", message.id)).w(2.0).fill(marker))
        .child(col().w(gutter).shrink().items_center().pt(dot_top).child(dot))
        .child(content);
    col().w_full().child(row_el).child(divider(p))
}

fn swipe_trough(message: &MessageSummary, m: &Metrics, p: &ThemePalette) -> El {
    let archive_id = message.id.clone();
    let pad_y = if m.compact { 7.0 } else { 10.0 };
    col()
        .key(format!("mobile-swipe-trough-{}", message.id))
        .w_full()
        .child(
            row()
                .key(format!("mobile-row-{}", message.id))
                .w_full()
                .min_w(0.0)
                .items_center()
                .justify_between()
                .gap(10.0)
                .px(m.mobile_pad_x)
                .py(pad_y)
                .fill(p.input)
                .border(1.0, p.divider)
                .shadow(1.0, 2.0, p.shadow)
                .on_press(move |s: &mut AppState| s.clear_swiped_row())
                .child(
                    col().grow(1.0).min_w(0.0).gap(m.mobile_row_gap)
                        .child(
                            text(message.from.short_label().to_owned())
                                .font(type_::TITLE)
                                .color(p.text_primary)
                                .truncate(),
                        )
                        .child(
                            text(message.subject.clone())
                                .font(type_::LABEL)
                                .color(p.text_secondary)
                                .truncate(),
                        ),
                )
                .child(
                    row()
                        .key(format!("mobile-swipe-archive-{}", message.id))
                        .role("button")
                        .w_fit()
                        .h(40.0)
                        .items_center()
                        .gap(5.0)
                        .px(10.0)
                        .radius(8.0)
                        .fill(p.danger)
                        .hover(p.danger.alpha(0.88))
                        .press(p.danger.alpha(0.75))
                        .on_press(move |s: &mut AppState| {
                            s.queue_effect(UiEffect::ArchiveMessage(archive_id.clone()));
                            s.clear_swiped_row();
                        })
                        .child(icon(&icons::ARCHIVE, 15.0).color(p.accent_ink))
                        .child(text("归档").font(type_::LABEL).color(p.accent_ink)),
                ),
        )
        .child(divider(p))
}
