//! Z1 pure navigation sidebar: unified folders, multi-account tree, local folders, and tags.
//! Expanded width 228 pt, collapsed width 52 pt with bare icon buttons.

use hato_domain::{FolderKind, Tag};
use rune::tok::type_;
use rune::{Color, El, Icon, ScrollSpec, col, el, icon, row, text};

use super::density::{Metrics, metrics};
use crate::components::{divider, hover_tooltip};
use crate::model::AppState;
use crate::theme::ThemePalette;
use crate::theme::icons;

/// Width of the expanded sidebar in logical points.
pub const EXPANDED_WIDTH: f32 = 228.0;
/// Width of the collapsed sidebar in logical points.
pub const COLLAPSED_WIDTH: f32 = 52.0;

/// Z1 sidebar with unified folders, multi-account folders, local folders, and tags.
pub fn sidebar_view(state: &AppState, p: &ThemePalette) -> El {
    let collapsed = state.settings.sidebar_collapsed;
    let m = metrics(state);
    let width = if collapsed { COLLAPSED_WIDTH } else { state.sidebar_width() };
    col()
        .key(if collapsed { "sidebar-collapsed" } else { "sidebar-expanded" })
        .w(width).h_full().shrink().min_h(0.0).fill(p.sidebar).border(1.0, p.border)
        .py(m.side_py).gap(m.side_gap)
        .child(scroll_body(state, p, &m, collapsed))
}

fn scroll_body(state: &AppState, p: &ThemePalette, m: &Metrics, collapsed: bool) -> El {
    let mut body = col().key("sidebar-scroll").grow(1.0).min_h(0.0).w_full().gap(2.0)
        .scroll(ScrollSpec::default());
    if !collapsed {
        body = body.child(section_label("sidebar-mail-label", "邮件", m, p));
    }
    let unread = state.unread_count();
    let starred = state.messages.iter().filter(|m| m.is_starred).count() as u32;
    let drafts = kind_unread(state, FolderKind::Drafts);
    let inbox_active = kind_active(state, FolderKind::Inbox)
        || (state.selected_folder.is_none() && state.selected_tag.is_none());
    body = body
        .child(nav_item("sidebar-unified-inbox", &icons::INBOX, "统一收件箱", "I", Some(unread),
            inbox_active, collapsed, m, p, |s| select_kind(s, FolderKind::Inbox)))
        .child(nav_item("sidebar-starred", &icons::STAR, "星标", "S", Some(starred),
            kind_active(state, FolderKind::Starred), collapsed, m, p, |s| select_kind(s, FolderKind::Starred)))
        .child(nav_item("sidebar-drafts", &icons::FILE_TEXT, "草稿", "D", Some(drafts),
            kind_active(state, FolderKind::Drafts), collapsed, m, p, |s| select_kind(s, FolderKind::Drafts)))
        .child(nav_item("sidebar-sent", &icons::SEND, "已发送", "T", None,
            kind_active(state, FolderKind::Sent), collapsed, m, p, |s| select_kind(s, FolderKind::Sent)))
        .child(nav_item("sidebar-archive", &icons::ARCHIVE, "归档", "E", None,
            kind_active(state, FolderKind::Archive), collapsed, m, p, |s| select_kind(s, FolderKind::Archive)));

    if !state.accounts.is_empty() {
        body = if collapsed { body.child(divider(p)) }
            else { body.child(divider(p)).child(section_label("sidebar-accounts-label", "邮箱账号", m, p)) };
        body = body.children(super::sidebar_tree::account_rows(state, p, m, collapsed));
    }
    if !collapsed {
        body = body
            .child(divider(p))
            .child(section_label("sidebar-local-folders-label", "本地文件夹", m, p));
    }
    body = body.children(super::sidebar_tree::local_folder_rows(state, p, m, collapsed));

    if !state.tags.is_empty() {
        body = if collapsed { body.child(divider(p)) }
            else { body.child(divider(p)).child(section_label("sidebar-tags-label", "标签", m, p)) };
        for tag in &state.tags {
            let active = state.selected_tag.as_ref() == Some(&tag.id);
            body = body.child(tag_item(tag, active, collapsed, m, p));
        }
    }
    body
}

fn section_label(key: &'static str, label: &'static str, m: &Metrics, p: &ThemePalette) -> El {
    row().key(key).w_full().px(14.0).pt(m.section_pt).pb(m.section_pb)
        .child(text(label.to_owned()).font(type_::SECTION).color(p.text_muted).truncate())
}

fn kind_unread(state: &AppState, kind: FolderKind) -> u32 {
    state.folders.iter().find(|f| f.kind == kind).map_or(0, |f| f.unread_count)
}

fn kind_active(state: &AppState, kind: FolderKind) -> bool {
    state.selected_folder.as_ref()
        .is_some_and(|id| state.folders.iter().any(|f| &f.id == id && f.kind == kind))
}

fn select_kind(state: &mut AppState, kind: FolderKind) {
    if let Some(folder) = state.folders.iter().find(|f| f.kind == kind) {
        state.select_folder(folder.id.clone());
    } else {
        state.selected_folder = None;
        state.selected_tag = None;
        state.clear_selected_message();
        state.swiped_row = None;
    }
}

#[allow(clippy::too_many_arguments)]
fn nav_item(
    key: &'static str, glyph: &'static Icon, label: &'static str, shortcut: &'static str,
    count: Option<u32>, active: bool, collapsed: bool, m: &Metrics, p: &ThemePalette,
    action: impl Fn(&mut AppState) + 'static,
) -> El {
    let ink = if active { p.accent } else { p.text_muted };
    let fill = if active { p.selected } else { Color::TRANSPARENT };
    if collapsed {
        let button = el().key(key).role("button").label(label).size(36.0, 36.0).center()
            .radius(8.0).fill(fill).hover(p.hover).press(p.selected).on_press(action)
            .child(icon(glyph, 17.0).color(ink));
        return row().w_full().justify_center()
            .child(hover_tooltip(button, key, label, Some(shortcut)));
    }
    let mut item = row().key(key).role("button").label(label).w_full().items_center().gap(m.nav_gap)
        .px(10.0).py(m.nav_py).radius(7.0).fill(fill).hover(p.hover).press(p.selected).on_press(action)
        .child(icon(glyph, m.nav_icon).color(ink))
        .child(text(label).font(if active { type_::TITLE } else { type_::BODY })
            .color(if active { p.text_primary } else { p.text_secondary }).grow(1.0).truncate());
    if let Some(n) = count.filter(|n| *n > 0) {
        item = item.child(
            text(n.to_string())
                .key(format!("{key}-count"))
                .font(type_::LABEL)
                .color(if active { p.accent } else { p.text_muted }),
        );
    }
    row().w_full().px(m.sidebar_wrap_px).child(item)
}

fn tag_item(tag: &Tag, active: bool, collapsed: bool, m: &Metrics, p: &ThemePalette) -> El {
    let swatch = rune::hex(&tag.color_hex).unwrap_or(p.accent);
    let id = tag.id.clone();
    let action = move |s: &mut AppState| s.select_tag(id.clone());
    if collapsed {
        let button = el().key("sidebar-tag").role("button").label(tag.name.clone()).size(36.0, 36.0)
            .center().radius(8.0).fill(if active { p.selected } else { Color::TRANSPARENT })
            .hover(p.hover).press(p.selected).on_press(action)
            .child(el().size(10.0, 10.0).radius(5.0).fill(swatch));
        return row().w_full().justify_center()
            .child(hover_tooltip(button, "sidebar-tag", tag.name.clone(), None));
    }
    row().w_full().px(m.sidebar_wrap_px).child(
        row().key(format!("sidebar-tag-{}", tag.id)).role("button").label(tag.name.clone())
            .w_full().items_center().gap(m.tree_gap).px(10.0).py(m.tree_py).radius(7.0)
            .fill(if active { p.selected } else { Color::TRANSPARENT })
            .hover(p.hover).press(p.selected).on_press(action)
            .child(el().size(8.0, 8.0).radius(4.0).fill(swatch))
            .child(text(tag.name.clone()).font(if active { type_::TITLE } else { type_::BODY })
                .color(if active { p.text_primary } else { p.text_secondary }).grow(1.0).truncate()),
    )
}
