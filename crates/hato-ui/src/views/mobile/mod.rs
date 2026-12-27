//! Mobile (< 720 pt) mail views: unified inbox, swipe tray, full-bleed reader, and drawer.

pub mod drawer;
pub mod inbox;
mod inbox_row;
pub mod reader;

use rune::{El, col};

use crate::model::AppState;
use crate::theme::ThemePalette;

pub use drawer::mobile_drawer_overlay;
pub use inbox::mobile_inbox_view;
pub use reader::mobile_reader_view;

/// Mobile mail workspace: inbox or reader, with the drawer always overlaid on top when open.
pub fn mail_view(state: &AppState, p: &ThemePalette, scale: f32) -> El {
    let base = if state.selected_message.is_some() {
        mobile_reader_view(state, p, scale)
    } else {
        mobile_inbox_view(state, p)
    };
    let mut shell = col()
        .key("mobile-mail-shell")
        .w_full()
        .h_full()
        .fill(p.list)
        .min_h(0.0)
        .child(base);
    if state.mobile_drawer_open {
        shell = shell.child(mobile_drawer_overlay(state, p));
    }
    shell
}
