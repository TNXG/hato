//! Side-effect queue, undo-send lifecycle, and appearance/sidebar toggles.

use hato_domain::{DesktopLayout, Draft, ThemeMode};

use crate::model::effects::UiEffect;
use crate::model::state::{AppState, Route, UndoSendToast};

impl AppState {
    /// Queue a draft for undo send and return to the mail view.
    pub fn queue_undo_send(&mut self, draft: Draft) {
        self.undo_send = Some(UndoSendToast {
            draft,
            seconds_left: self.settings.undo_send_secs,
        });
        self.open_mail();
    }

    /// Cancel the pending send, keeping the draft for re-editing.
    pub fn cancel_undo_send(&mut self) -> Option<Draft> {
        self.undo_send.take().map(|toast| toast.draft)
    }

    /// Advance the undo countdown by one second, yielding the draft when it expires.
    pub fn tick_undo_send(&mut self) -> Option<Draft> {
        let due = {
            let toast = self.undo_send.as_mut()?;
            toast.seconds_left = toast.seconds_left.saturating_sub(1);
            toast.seconds_left == 0
        };
        if due {
            self.undo_send.take().map(|toast| toast.draft)
        } else {
            None
        }
    }

    pub fn queue_effect(&mut self, effect: UiEffect) {
        self.pending_effects.push(effect);
    }

    /// Take all pending side effects for the host controller to apply.
    pub fn drain_effects(&mut self) -> Vec<UiEffect> {
        std::mem::take(&mut self.pending_effects)
    }

    pub fn set_theme(&mut self, mode: ThemeMode) {
        self.settings.theme = mode;
        if !mode.is_dark() {
            self.last_light_theme = mode;
        }
    }

    pub fn toggle_theme(&mut self) -> ThemeMode {
        if self.settings.theme.is_dark() {
            self.settings.theme = self.last_light_theme;
        } else {
            self.last_light_theme = self.settings.theme;
            self.settings.theme = ThemeMode::SumiDark;
        }
        self.settings.theme
    }

    pub fn toggle_layout(&mut self) -> DesktopLayout {
        self.settings.layout = self.settings.layout.toggled();
        self.settings.layout
    }

    pub fn toggle_sidebar(&mut self) -> bool {
        self.settings.sidebar_collapsed = !self.settings.sidebar_collapsed;
        self.settings.sidebar_collapsed
    }

    /// Whether the app is on the onboarding route.
    pub fn is_onboarding(&self) -> bool {
        matches!(self.active_route, Route::Onboarding)
    }
}
