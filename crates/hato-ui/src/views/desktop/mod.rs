//! Desktop (>= 720 pt) mail views: Z1 sidebar, Z2 list or table, and Z3 reader.
//!
//! `ThreePane` lays sidebar, list, and reader side by side with draggable column dividers.
//! `HorizontalTable` keeps the Z1 sidebar and stacks the high-density mail table above
//! the Z3 reading paper with both horizontal and vertical drag dividers.

pub(crate) mod density;
pub mod list;
pub mod reader;
mod resize;
pub mod sidebar;
mod sidebar_tree;
pub mod table;
pub mod titlebar;
mod titlebar_window;

use hato_domain::DesktopLayout;
use rune::{El, col, el, row};

use crate::model::AppState;
use crate::theme::ThemePalette;

pub use list::list_view;
pub use reader::reader_view;
pub use sidebar::sidebar_view;
pub use table::table_view;
pub use titlebar::{TITLEBAR_HEIGHT, titlebar_view};

/// Desktop mail workspace honoring the active [`DesktopLayout`] with draggable pane dividers.
pub fn mail_view(state: &AppState, p: &ThemePalette, scale: f32) -> El {
    let (sidebar_w, list_w) = resize::effective_widths(state);
    let sidebar = sidebar_view(state, p).w(sidebar_w);
    let panes = row()
        .key("desktop-mail-panes")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .child(sidebar);
    let panes = match state.settings.layout {
        DesktopLayout::ThreePane => panes
            .child(list_view(state, p).w(list_w))
            .child(reader_view(state, p, scale)),
        DesktopLayout::HorizontalTable => {
            let ratio = resize::effective_table_ratio(state);
            let stacked = col()
                .key("table-workspace-panes")
                .w_full()
                .h_full()
                .min_w(0.0)
                .min_h(0.0)
                .child(table_view(state, p).grow(ratio))
                .child(reader_view(state, p, scale).grow(1.0 - ratio));
            let handle_track = col()
                .key("table-resize-track")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .child(el().grow(ratio).w_full().min_h(0.0).a11y_hidden())
                .child(resize::table_handle(state, ratio, p))
                .child(el().grow(1.0 - ratio).w_full().min_h(0.0).a11y_hidden());
            panes.child(
                el().key("table-workspace")
                    .grow(1.0)
                    .h_full()
                    .min_w(0.0)
                    .min_h(0.0)
                    .fill(p.list)
                    .child(stacked)
                    .child(handle_track),
            )
        }
    };
    let mut shell = el()
        .key("desktop-mail")
        .w_full()
        .h_full()
        .fill(p.sidebar)
        .min_h(0.0)
        .child(panes);
    if !state.settings.sidebar_collapsed {
        shell = shell.child(resize::sidebar_handle(state, sidebar_w, p));
    }
    if state.settings.layout == DesktopLayout::ThreePane {
        shell = shell.child(resize::list_handle(state, sidebar_w, list_w, p));
    }
    shell
}
