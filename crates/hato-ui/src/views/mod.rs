//! Responsive router for hato: dispatches desktop/mobile mail, compose, settings, and overlays.

pub mod appearance;
pub mod compose;
pub mod desktop;
pub mod mobile;
pub mod onboarding;
mod reader_body;
pub mod settings;

use rune::{Cursor, Cx, El, col, el};

use crate::model::{AppState, Route};
use crate::theme::palette;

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
    let content = if mobile {
        col().key("hato-content").w_full().h_full().min_h(0.0)
            .child(shell(state, &p, true, scale))
    } else {
        col().key("hato-content").w_full().h_full().min_h(0.0)
            .child(desktop::titlebar_view(state, &p, maximized))
            .child(
                el().key("hato-content-body").grow(1.0).min_h(0.0).w_full()
                    .child(shell(state, &p, false, scale)),
            )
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

fn shell(state: &AppState, p: &crate::theme::ThemePalette, mobile: bool, scale: f32) -> El {
    match &state.active_route {
        Route::Onboarding => onboarding::onboarding_view(state, p, mobile),
        Route::Mail if mobile => mobile::mail_view(state, p, scale),
        Route::Mail => desktop::mail_view(state, p, scale),
        Route::Compose(draft) => compose::composer_view(state, draft, p),
        Route::Settings(_) => settings::settings_view(state, p, mobile),
    }
}
