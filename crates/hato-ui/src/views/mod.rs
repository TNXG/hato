//! Responsive router for hato: dispatches desktop/mobile mail, compose, settings, and overlays.

pub mod appearance;
pub mod compose;
pub mod desktop;
pub mod mobile;
pub mod onboarding;
mod reader_body;
pub mod settings;

use rune::tok::type_;
use rune::{Cursor, Cx, El, col, el, row, text};

use crate::model::{AppState, Route, UiEffect};
use crate::theme::{ThemePalette, palette};

/// Consistent system-folder presentation without changing server names or identifiers.
pub(crate) fn folder_presentation(folder: &hato_domain::Folder) -> (&str, &'static rune::Icon) {
    use hato_domain::FolderKind;
    use crate::theme::icons;

    match folder.kind {
        FolderKind::Inbox => ("收件箱", &icons::INBOX),
        FolderKind::Starred => ("星标", &icons::STAR),
        FolderKind::Drafts => ("草稿", &icons::FILE_TEXT),
        FolderKind::Sent => ("已发送", &icons::SEND),
        FolderKind::Archive => ("归档", &icons::ARCHIVE),
        FolderKind::Trash => ("已删除邮件", &icons::TRASH),
        FolderKind::Junk => ("垃圾邮件", &icons::SHIELD_ALERT),
        FolderKind::Custom => (&folder.name, &icons::FOLDER),
    }
}

pub(crate) fn selected_list_title(state: &AppState) -> &str {
    if let Some(tag_id) = &state.selected_tag
        && let Some(tag) = state.tags.iter().find(|tag| &tag.id == tag_id)
    {
        return &tag.name;
    }
    if let Some(folder_id) = &state.selected_folder
        && let Some(folder) = state.folders.iter().find(|folder| &folder.id == folder_id)
    {
        return folder_presentation(folder).0;
    }
    "统一收件箱"
}

/// Root view: renders the complete responsive UI for the current state and window width.
///
/// Widths at or above [`AppState::MOBILE_BREAKPOINT`] use the desktop shell; narrower widths
/// switch to the mobile inbox/reader/drawer. The Ctrl+K command palette and undo-send toast
/// float above whichever shell is active.
pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    // Pressable elements show the pointing hand unless they set their own cursor or are
    // disabled; text fields and links keep their native cursors.
    cx.press_cursor(Cursor::Pointer);
    let p = palette(state.settings.theme);
    let mobile = AppState::is_mobile_width(cx.window_size().0);
    let fill = if mobile { p.list } else { p.sidebar };
    let maximized = cx.is_maximized();
    let scale = cx.env().scale;
    let notice = if matches!(state.active_route, Route::Mail) {
        state.read_sync_error.as_deref()
    } else {
        None
    };
    let mut content = col().key("hato-content").w_full().h_full().min_h(0.0);
    if !mobile {
        content = content.child(desktop::titlebar_view(state, &p, maximized));
    }
    if let Some(error) = notice {
        content = content.child(read_sync_notice(error, &p));
    }
    let body = shell(state, &p, mobile, scale);
    let content = if mobile && notice.is_none() {
        content.child(body)
    } else {
        content.child(el().key("hato-content-body").grow(1.0).min_h(0.0).w_full().child(body))
    };
    let mut root = el().key("hato-root").w_full().h_full().fill(fill).child(content);
    if state.command_palette_open {
        root = root.child(compose::command_palette_overlay(state, &p));
    }
    if let Some(toast) = compose::undo_send_toast(state, &p) {
        root = root.child(toast);
    }
    root
}

fn read_sync_notice(error: &str, p: &ThemePalette) -> El {
    let label = format!("已读状态未同步：{error}");
    row().key("read-sync-notice").role("status").label(label.clone())
        .w_full().shrink().px(12.0).gap(8.0).items_center().fill(p.warning.alpha(0.12))
        .child(text(label).font(type_::LABEL).color(p.text_primary)
            .grow(1.0).min_w(0.0).wrap())
        .child(
            row().key("read-sync-retry").role("button").label("重试同步")
                .h(40.0).shrink().px(8.0).items_center().hover(p.hover)
                .on_press(|s: &mut AppState| s.queue_effect(UiEffect::RefreshInbox))
                .child(text("重试").font(type_::LABEL).color(p.accent)),
        )
}

fn shell(state: &AppState, p: &ThemePalette, mobile: bool, scale: f32) -> El {
    match &state.active_route {
        Route::Onboarding => onboarding::onboarding_view(state, p, mobile),
        Route::Mail if mobile => mobile::mail_view(state, p, scale),
        Route::Mail => desktop::mail_view(state, p, scale),
        Route::Compose(draft) => compose::composer_view(state, draft, p),
        Route::Settings(_) => settings::settings_view(state, p, mobile),
    }
}
