//! Multi-account collapsible folder tree and local folders for the desktop sidebar.

use hato_domain::{Account, Folder, FolderKind};
use rune::tok::type_;
use rune::{Color, El, Icon, el, icon, row, text};

use super::density::Metrics;
use crate::components::hover_tooltip;
use crate::model::AppState;
use crate::theme::ThemePalette;
use crate::theme::icons;
use crate::views::folder_presentation;

/// Account headers plus their folders (collapsible per account), without protocol tags.
pub(super) fn account_rows(
    state: &AppState,
    p: &ThemePalette,
    m: &Metrics,
    collapsed: bool,
) -> Vec<El> {
    let mut rows = Vec::new();
    for account in &state.accounts {
        let folders: Vec<&Folder> = state
            .folders
            .iter()
            .filter(|folder| folder.account_id.as_ref() == Some(&account.id))
            .collect();
        if collapsed {
            for folder in folders {
                rows.push(folder_row(
                    format!("sidebar-account-folder-{}", folder.id),
                    folder,
                    state.selected_folder.as_ref() == Some(&folder.id),
                    true,
                    m,
                    p,
                ));
            }
            continue;
        }
        rows.push(account_header(account, state, m, p));
        if state.is_account_collapsed(&account.id) {
            continue;
        }
        for folder in folders {
            rows.push(folder_row(
                format!("sidebar-account-folder-{}", folder.id),
                folder,
                state.selected_folder.as_ref() == Some(&folder.id),
                false,
                m,
                p,
            ));
        }
    }
    rows
}

fn account_header(account: &Account, state: &AppState, m: &Metrics, p: &ThemePalette) -> El {
    let expanded = !state.is_account_collapsed(&account.id);
    let glyph: &'static Icon = if expanded { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let id = account.id.clone();
    row().key(format!("sidebar-account-{}", account.id))
        .role("button")
        .label(account.display_name.clone())
        .checked(expanded)
        .w_full()
        .items_center()
        .gap(m.tree_gap - 1.0)
        .px(10.0)
        .py(m.nav_py - 1.0)
        .radius(7.0)
        .hover(p.hover)
        .press(p.selected)
        .on_press(move |s: &mut AppState| s.toggle_account_collapsed(id.clone()))
        .child(icon(glyph, 13.0).color(p.text_muted))
        .child(
            text(account.display_name.clone())
                .font(type_::TITLE)
                .color(p.text_primary)
                .grow(1.0)
                .truncate(),
        )
}

pub(super) fn local_folder_rows(
    state: &AppState,
    p: &ThemePalette,
    m: &Metrics,
    collapsed: bool,
) -> Vec<El> {
    state
        .folders
        .iter()
        .filter(|folder| folder.account_id.is_none() && folder.kind == FolderKind::Custom)
        .map(|folder| {
            folder_row(
                format!("sidebar-local-folder-{}", folder.id),
                folder,
                state.selected_folder.as_ref() == Some(&folder.id),
                collapsed,
                m,
                p,
            )
        })
        .collect()
}

fn folder_row(
    key: String,
    folder: &Folder,
    active: bool,
    collapsed: bool,
    m: &Metrics,
    p: &ThemePalette,
) -> El {
    let (label, glyph) = folder_presentation(folder);
    let id = folder.id.clone();
    let action = move |s: &mut AppState| s.select_folder(id.clone());
    if collapsed {
        let ink = if active { p.accent } else { p.text_muted };
        let button = el()
            .key(key.clone())
            .role("button")
            .label(label.to_owned())
            .size(36.0, 36.0)
            .center()
            .radius(8.0)
            .fill(if active { p.selected } else { Color::TRANSPARENT })
            .hover(p.hover)
            .press(p.selected)
            .on_press(action)
            .child(icon(glyph, 16.0).color(ink));
        return row()
            .w_full()
            .justify_center()
            .child(hover_tooltip(button, "sidebar-folder", label.to_owned(), None));
    }
    let mut item = row()
        .key(key)
        .role("button")
        .label(label.to_owned())
        .w_full()
        .items_center()
        .gap(m.tree_gap)
        .px(10.0)
        .py(m.tree_py)
        .radius(7.0)
        .fill(if active { p.selected } else { Color::TRANSPARENT })
        .hover(p.hover)
        .press(p.selected)
        .on_press(action)
        .child(icon(glyph, m.nav_icon - 1.0).color(if active { p.accent } else { p.text_muted }))
        .child(
            text(label.to_owned())
                .font(if active { type_::TITLE } else { type_::BODY })
                .color(if active { p.text_primary } else { p.text_secondary })
                .grow(1.0)
                .truncate(),
        );
    if folder.unread_count > 0 {
        item = item.child(
            text(folder.unread_count.to_string())
                .font(type_::LABEL)
                .color(if active { p.accent } else { p.text_muted }),
        );
    }
    row().w_full().px(m.sidebar_wrap_px).child(item)
}
