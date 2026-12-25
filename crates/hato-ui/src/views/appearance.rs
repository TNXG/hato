//! Shared appearance controls (color scheme + density) and live sample-inbox preview.
//!
//! Both onboarding step 2 and Settings -> Appearance call these so the two surfaces stay in sync.

mod controls;
mod preview;

use hato_domain::{Density, DesktopLayout, ThemeMode};
use rune::El;

use crate::model::{AppState, UiEffect};
use crate::theme::ThemePalette;

/// Shared segmented radio selectors for color scheme and layout density.
pub fn controls(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    controls::controls(state, p, mobile)
}

/// Segmented radio selectors for color scheme, density, and desktop layout in one group.
pub fn controls_with_layout(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    controls::controls_with_layout(state, p, mobile)
}

/// Non-interactive sample inbox preview that tracks theme, density, and available width.
pub fn preview(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    preview::preview(state, p, mobile)
}

/// Switch color scheme; only a real change queues a settings save.
pub(crate) fn select_theme(state: &mut AppState, mode: ThemeMode) {
    if state.settings.theme != mode {
        state.set_theme(mode);
        state.queue_effect(UiEffect::SaveSettings);
    }
}

/// Switch layout density; only a real change queues a settings save.
pub(crate) fn select_density(state: &mut AppState, density: Density) {
    if state.settings.density != density {
        state.settings.density = density;
        state.queue_effect(UiEffect::SaveSettings);
    }
}

/// Switch desktop layout; only a real change queues a settings save.
pub(crate) fn select_layout(state: &mut AppState, layout: DesktopLayout) {
    if state.settings.layout != layout {
        state.toggle_layout();
        state.queue_effect(UiEffect::SaveSettings);
    }
}
