//! Step 3: one-page progressive email connection with live account preview.
mod actions;
mod busy;
mod connected;
mod detect;
mod form;
mod preview;
mod status;

use rune::{El, ScrollSpec, col};

use crate::model::AppState;
use crate::theme::ThemePalette;

/// Desktop connect stage top offset: title starts around y=108 in a 960x640 window.
pub(super) const DESKTOP_TOP_PAD: f32 = 66.0;

/// Connect panel filling the onboarding stage; scrolling is owned here.
pub(super) fn step_panel(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let inner = if state.onboarding.connected {
        connected::panel(state, p, mobile)
    } else {
        form::panel(state, p, mobile)
    };
    let mut stage = col()
        .key("onboarding-step-connect")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(p.reading)
        .items_center()
        .scroll(ScrollSpec::default());
    if state.onboarding.connected && !mobile {
        stage = stage.justify_center();
    }
    stage.child(inner)
}
