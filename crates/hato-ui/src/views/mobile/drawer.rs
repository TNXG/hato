//! Mobile (< 720 pt) navigation drawer overlay: scrim, elevated 300 pt left panel with unified
//! folders, accounts, local folders, tags, and a single bottom settings row.

use hato_domain::{Account, Folder, FolderKind, Tag};
use rune::tok::type_;
use rune::{El, Icon, ScrollSpec, col, el, hex, icon, row, text};

use crate::components::divider;
use crate::model::{AppState, SettingsSection};
use crate::theme::ThemePalette;
use crate::theme::icons;
use crate::views::desktop::density::{Metrics, metrics};

/// Scrim + elevated left drawer; hidden when the drawer is closed.
pub fn mobile_drawer_overlay(state: &AppState, p: &ThemePalette) -> El {
    if !state.mobile_drawer_open {
        return el().key("mobile-drawer-overlay").hidden(true);
    }
    let m = metrics(state);
    let mut body = col().key("mobile-drawer-scroll").grow(1.0).min_h(0.0)
        .py(m.mobile_drawer_py).scroll(ScrollSpec::default());

    let unified: Vec<&Folder> = state
        .folders
        .iter()
        .filter(|f| f.kind != FolderKind::Custom && f.account_id.is_none())
        .collect();
    let local: Vec<&Folder> = state
        .folders
        .iter()
        .filter(|f| f.kind == FolderKind::Custom || f.account_id.is_some())
        .collect();

    body = body.child(section_label("统一文件夹", &m, p));
    for folder in unified {
        body = body.child(folder_row(folder, state, &m, p));
    }
    if !state.accounts.is_empty() {
        body = body.child(section_label("账号", &m, p));
        for account in &state.accounts {
            body = body.child(account_row(account, state, &m, p));
        }
    }
    if !local.is_empty() {
        body = body.child(section_label("本地文件夹", &m, p));
        for folder in local {
            body = body.child(folder_row(folder, state, &m, p));
        }
    }
    if !state.tags.is_empty() {
        body = body.child(section_label("标签", &m, p));
        for tag in &state.tags {
            body = body.child(tag_row(tag, state, &m, p));
        }
    }

    let scrim = el()
        .key("mobile-drawer-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(p.scrim)
        .on_press(|s: &mut AppState| s.close_mobile_drawer());

    let settings_h = if m.compact { 48.0 } else { 52.0 };
    let drawer = col()
        .key("mobile-drawer")
        .w(300.0)
        .h_full()
        .min_h(0.0)
        .shrink()
        .fill(p.sidebar)
        .border(1.0, p.border)
        .shadow(8.0, 24.0, p.shadow)
        .child(body)
        .child(divider(p))
        .child(
            row()
                .key("mobile-drawer-settings")
                .role("button")
                .label("设置")
                .w_full()
                .h(settings_h)
                .items_center()
                .gap(m.mobile_drawer_gap)
                .px(16.0)
                .hover(p.hover)
                .press(p.selected)
                .on_press(|s: &mut AppState| s.open_settings(SettingsSection::FilterRules))
                .child(icon(&icons::SETTINGS, 16.0).color(p.text_secondary))
                .child(text("设置").font(type_::BODY).color(p.text_primary).grow(1.0)),
        );

    row()
        .key("mobile-drawer-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .child(scrim)
        .child(drawer)
}

fn section_label(label: &'static str, m: &Metrics, p: &ThemePalette) -> El {
    text(label)
        .font(type_::SECTION)
        .color(p.text_muted)
        .w_full()
        .px(16.0)
        .pt(m.mobile_section_pt)
        .pb(m.mobile_section_pb)
}

fn row_chrome(item: El, m: &Metrics, p: &ThemePalette) -> El {
    item.h(m.mobile_drawer_h)
        .items_center()
        .gap(m.mobile_drawer_gap)
        .px(12.0)
        .radius(8.0)
        .hover(p.hover)
        .press(p.selected)
}

fn folder_row(folder: &Folder, state: &AppState, m: &Metrics, p: &ThemePalette) -> El {
    let selected = state.selected_tag.is_none()
        && state.selected_folder.as_ref() == Some(&folder.id);
    let mut item = row_chrome(
        row()
            .key(format!("mobile-folder-row-{}", folder.id))
            .role("button")
            .label(folder.name.clone())
            .w_full()
            .child(icon(folder_glyph(folder.kind), 16.0).color(if selected {
                p.accent
            } else {
                p.text_secondary
            }))
            .child(
                text(folder.name.clone())
                    .font(type_::BODY)
                    .color(if selected { p.text_primary } else { p.text_secondary })
                    .grow(1.0)
                    .single_line(),
            ),
        m,
        p,
    );
    if selected {
        item = item.fill(p.selected);
    }
    if folder.unread_count > 0 {
        item = item.child(
            text(folder.unread_count.to_string())
                .font(type_::LABEL)
                .color(if selected { p.accent } else { p.text_muted }),
        );
    }
    let id = folder.id.clone();
    item.on_press(move |s: &mut AppState| {
        s.select_folder(id.clone());
        s.close_mobile_drawer();
    })
}

fn account_row(account: &Account, state: &AppState, m: &Metrics, p: &ThemePalette) -> El {
    let target = state
        .folders
        .iter()
        .find(|f| f.account_id.as_ref() == Some(&account.id))
        .map(|f| f.id.clone());
    row_chrome(
        row()
            .key(format!("mobile-account-row-{}", account.id))
            .role("button")
            .label(account.display_name.clone())
            .w_full()
            .on_press(move |s: &mut AppState| {
                if let Some(folder_id) = target.clone() {
                    s.select_folder(folder_id);
                }
                s.close_mobile_drawer();
            })
            .child(icon(&icons::INBOX, 16.0).color(p.text_muted))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(account.display_name.clone())
                            .font(type_::BODY)
                            .color(p.text_primary)
                            .single_line(),
                    )
                    .child(
                        text(account.email.clone())
                            .font(type_::LABEL)
                            .color(p.text_muted)
                            .single_line(),
                    ),
            ),
        m,
        p,
    )
}

fn tag_row(tag: &Tag, state: &AppState, m: &Metrics, p: &ThemePalette) -> El {
    let selected = state.selected_tag.as_ref() == Some(&tag.id);
    let swatch = hex(&tag.color_hex).unwrap_or(p.accent);
    let mut item = row_chrome(
        row()
            .key(format!("mobile-tag-row-{}", tag.id))
            .role("button")
            .label(tag.name.clone())
            .w_full()
            .child(el().size(9.0, 9.0).radius(4.5).fill(swatch))
            .child(
                text(tag.name.clone())
                    .font(type_::BODY)
                    .color(if selected { p.text_primary } else { p.text_secondary })
                    .grow(1.0)
                    .single_line(),
            ),
        m,
        p,
    );
    if selected {
        item = item.fill(p.selected);
    }
    let id = tag.id.clone();
    item.on_press(move |s: &mut AppState| {
        s.select_tag(id.clone());
        s.close_mobile_drawer();
    })
}

fn folder_glyph(kind: FolderKind) -> &'static Icon {
    match kind {
        FolderKind::Inbox => &icons::INBOX,
        FolderKind::Starred => &icons::STAR,
        FolderKind::Drafts => &icons::FILE_TEXT,
        FolderKind::Sent => &icons::SEND,
        FolderKind::Archive => &icons::ARCHIVE,
        FolderKind::Trash => &icons::TRASH,
        FolderKind::Custom => &icons::FOLDER,
    }
}
