//! Z2 message list pane: 356 pt tonal list with header controls, editable search input,
//! underline filter tabs, and full-bleed scrollable rows separated by hairlines.

use hato_domain::{FilterTab, MessageSummary};
use rune::tok::type_;
use rune::{Color, El, ScrollSpec, col, el, icon, row, text};
use rune_kit::TextInput;

use super::density::{Metrics, metrics};
use crate::components::{divider, tag_badge, underline_filter_tab};
use crate::model::{AppState, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons;

/// Width of the Z2 list pane in logical points.
pub const LIST_WIDTH: f32 = 356.0;

/// Z2 message list pane for the selected folder/tag, filter tab, and search query.
pub fn list_view(state: &AppState, p: &ThemePalette) -> El {
    let messages = state.filtered_messages();
    let m = metrics(state);
    col()
        .key("list-pane")
        .w(state.list_width()).h_full().shrink().min_h(0.0)
        .fill(p.list).border(1.0, p.border)
        .child(header(state, &m, p))
        .child(search_input(state, &m))
        .child(filter_row(state, p))
        .child(list_rows(&messages, state, &m, p))
}

fn pane_title(state: &AppState) -> String {
    if let Some(tag_id) = &state.selected_tag
        && let Some(tag) = state.tags.iter().find(|t| &t.id == tag_id)
    {
        return tag.name.clone();
    }
    if let Some(folder_id) = &state.selected_folder
        && let Some(folder) = state.folders.iter().find(|f| &f.id == folder_id)
    {
        return folder.name.clone();
    }
    "统一收件箱".to_owned()
}

fn header(state: &AppState, m: &Metrics, p: &ThemePalette) -> El {
    let unread = state.unread_count();
    let pad_x = if m.compact { 10.0 } else { 12.0 };
    let mut title_row = row().grow(1.0).min_w(0.0).items_center().justify_between().gap(8.0)
        .child(text(pane_title(state)).font(type_::TITLE).color(p.text_primary).truncate());
    if unread > 0 {
        title_row = title_row.child(unread_tag(unread, p));
    }
    row().key("list-header").w_full().px(pad_x).pt(m.header_pt).pb(m.header_pb)
        .items_center().gap(6.0)
        .child(title_row)
}

fn unread_tag(unread: u32, p: &ThemePalette) -> El {
    let label = format!("{unread} 封未读");
    text(label.clone())
        .key("list-unread-badge")
        .label(label)
        .font(type_::LABEL)
        .color(p.accent)
}

fn search_input(state: &AppState, m: &Metrics) -> El {
    let kit = crate::theme::kit(state.settings.theme);
    let input = TextInput::new(&state.search_input)
        .placeholder("搜索邮件")
        .label("搜索邮件")
        .width(None)
        .leading_icon(&icons::SEARCH)
        .clear_button()
        .on_edit(|s: &mut AppState| &mut s.search_input)
        .on_change(|s: &mut AppState, _| s.sync_search_from_input())
        .build(&kit)
        .key("list-search")
        .w_full()
        .min_w(0.0);
    let pad_x = if m.compact { 10.0 } else { 12.0 };
    row().key("list-search-wrap").w_full().px(pad_x).py(m.search_py).child(input)
}

fn filter_row(state: &AppState, p: &ThemePalette) -> El {
    let mut tabs = row().key("list-filter-tabs").w_full().px(6.0).items_center().gap(2.0);
    for tab in FilterTab::ALL {
        let active = state.filter_tab == tab;
        tabs = tabs.child(
            underline_filter_tab(tab, active, p).on_press(move |s: &mut AppState| s.set_filter_tab(tab)),
        );
    }
    col().w_full().child(tabs).child(divider(p))
}

fn list_rows(
    messages: &[&MessageSummary],
    state: &AppState,
    m: &Metrics,
    p: &ThemePalette,
) -> El {
    let mut list = col().key("list-rows").grow(1.0).min_h(0.0).w_full()
        .scroll(ScrollSpec::default());
    if messages.is_empty() {
        return list.child(
            col().key("list-empty").w_full().py(48.0).items_center().gap(8.0)
                .child(icon(&icons::INBOX, 24.0).color(p.text_muted))
                .child(text("没有符合条件的邮件").font(type_::BODY).color(p.text_muted)),
        );
    }
    let mut children: Vec<El> = Vec::with_capacity(messages.len() * 2);
    for (index, message) in messages.iter().enumerate() {
        let selected = state.selected_message.as_ref()
            .is_some_and(|detail| detail.summary.id == message.id);
        children.push(message_row(message, selected, state, m, p));
        if index + 1 < messages.len() {
            children.push(divider(p));
        }
    }
    list = list.children(children);
    list
}

fn message_row(
    message: &MessageSummary,
    selected: bool,
    state: &AppState,
    m: &Metrics,
    p: &ThemePalette,
) -> El {
    let unread = message.is_unread();
    let id = message.id.clone();
    let subject = if message.thread_count > 1 {
        format!("{} ({})", message.subject, message.thread_count)
    } else {
        message.subject.clone()
    };
    let mut top = row().w_full().min_w(0.0).items_center().gap(6.0)
        .child(text(message.from.short_label().to_owned())
            .font(if unread { type_::TITLE } else { type_::BODY })
            .color(if unread { p.text_primary } else { p.text_secondary }).grow(1.0).truncate());
    if message.is_starred {
        top = top.child(icon(&icons::STAR, 13.0).color(p.warning));
    }
    if message.has_attachments {
        top = top.child(icon(&icons::PAPERCLIP, 13.0).color(p.text_muted));
    }
    top = top.child(text(message.display_time.clone()).font(type_::LABEL).color(p.text_muted));

    let mut subject_row = row().w_full().min_w(0.0).items_center().gap(6.0)
        .child(text(subject).font(if unread { type_::TITLE } else { type_::BODY })
            .color(if unread { p.text_primary } else { p.text_secondary }).grow(1.0).truncate());
    if message.pgp.is_verified() {
        subject_row = subject_row.child(icon(&icons::SHIELD_CHECK, 13.0).color(p.success));
    } else if message.pgp.is_encrypted() {
        subject_row = subject_row.child(icon(&icons::LOCK, 13.0).color(p.accent));
    }

    let mut content = col().grow(1.0).min_w(0.0).gap(m.row_gap)
        .py(m.row_py).pr(m.row_pr)
        .child(top)
        .child(subject_row);
    if m.show_snippet {
        content = content.child(
            text(message.snippet.clone())
                .key(format!("list-snippet-{}", message.id))
                .font(type_::LABEL)
                .color(p.text_muted)
                .w_full()
                .min_w(0.0)
                .truncate(),
        );
    }
    if !message.tags.is_empty() {
        let mut tags = row().w_full().items_center().gap(4.0).pt(if m.compact { 1.0 } else { 2.0 });
        for tag_id in &message.tags {
            if let Some(tag) = state.tags.iter().find(|t| &t.id == tag_id) {
                tags = tags.child(tag_badge(tag, p));
            }
        }
        content = content.child(tags);
    }

    let marker = if selected { p.accent } else { Color::TRANSPARENT };
    let dot = if unread {
        el().key(format!("list-unread-dot-{}", message.id))
            .size(5.0, 5.0).shrink()
            .radius(m.dot_radius)
            .fill(p.unread_dot)
    } else {
        el().size(5.0, 5.0).shrink()
    };
    row().key(format!("list-row-{}", message.id)).role("button")
        .label(message.subject.clone()).w_full().min_w(0.0).items_stretch()
        .fill(if selected { p.selected } else { Color::TRANSPARENT })
        .hover(p.hover).press(p.selected)
        .on_press(move |s: &mut AppState| s.queue_effect(UiEffect::SelectMessage(id.clone())))
        .child(el().key(format!("list-row-bar-{}", message.id)).w(2.0).fill(marker))
        .child(
            col().w(m.row_gutter).shrink().items_center().pt(m.row_dot_top).child(dot),
        )
        .child(content)
}
