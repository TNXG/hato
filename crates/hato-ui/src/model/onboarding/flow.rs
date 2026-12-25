//! Onboarding step navigation, email/provider synchronization, and submission guards.
use hato_domain::{ProviderPresetId, SyncState, TlsMode};

use super::{
    OnboardingStep, builtin_oauth_client_id, detect_preset_for_email, email_domain, preset_defaults,
};
use crate::model::effects::UiEffect;
use crate::model::state::{AppState, Route};

impl AppState {
    /// Enter onboarding: first launch starts on Welcome, Settings opens Connect directly.
    pub fn open_onboarding(&mut self, can_cancel: bool) {
        self.onboarding.can_cancel = can_cancel;
        self.onboarding.step = if can_cancel {
            OnboardingStep::Connect
        } else {
            OnboardingStep::Welcome
        };
        self.onboarding.connected = false;
        self.onboarding.provider_picker_open = false;
        self.onboarding.show_advanced = false;
        self.onboarding.step_forward = true;
        self.onboarding.clear_credentials();
        self.sync_state = SyncState::Idle;
        self.active_route = Route::Onboarding;
        self.reset_transient();
    }

    /// Whether a login request is in flight and navigation/form edits must stay frozen.
    pub fn onboarding_login_busy(&self) -> bool {
        self.sync_state.is_busy()
    }

    /// Whether leaving onboarding through Cancel is allowed right now.
    ///
    /// Password connections in `Connecting`/`Syncing` forbid exit so background work and login
    /// events cannot land on another page; an OAuth wait can be cancelled safely.
    pub fn can_cancel_onboarding_now(&self) -> bool {
        self.onboarding.can_cancel
            && !matches!(self.sync_state, SyncState::Connecting | SyncState::Syncing { .. })
    }

    /// Welcome -> Appearance forward transition.
    pub fn start_onboarding_setup(&mut self) {
        if self.onboarding.connected || self.onboarding_login_busy() {
            return;
        }
        self.onboarding.step_forward = true;
        self.onboarding.step = OnboardingStep::Appearance;
    }

    /// Appearance -> Connect forward transition.
    pub fn open_onboarding_connect(&mut self) {
        if self.onboarding.connected || self.onboarding_login_busy() {
            return;
        }
        self.onboarding.step_forward = true;
        self.onboarding.step = OnboardingStep::Connect;
    }

    /// Return to the first-launch Welcome showcase; Settings-entered accounts cannot go back.
    pub fn back_to_onboarding_welcome(&mut self) {
        if self.onboarding.can_cancel
            || self.onboarding.connected
            || self.onboarding_login_busy()
        {
            return;
        }
        self.onboarding.step_forward = false;
        self.onboarding.step = OnboardingStep::Welcome;
    }

    /// Return from Connect to the appearance step; busy logins and Settings cannot go back.
    pub fn back_to_onboarding_appearance(&mut self) {
        if self.onboarding.can_cancel
            || self.onboarding.connected
            || self.onboarding_login_busy()
        {
            return;
        }
        self.onboarding.step_forward = false;
        self.onboarding.step = OnboardingStep::Appearance;
    }

    /// Leave onboarding when opened from Settings; no-op on first-launch boot or blocked busy.
    pub fn cancel_onboarding(&mut self) {
        if !self.can_cancel_onboarding_now() {
            return;
        }
        if matches!(self.sync_state, SyncState::WaitingOAuth { .. }) {
            self.queue_effect(UiEffect::CancelOAuth2Login);
        }
        self.onboarding.connected = false;
        self.onboarding.provider_picker_open = false;
        self.onboarding.clear_credentials();
        self.sync_state = SyncState::Idle;
        self.active_route = Route::Mail;
        self.reset_transient();
    }

    /// Abort a browser authorization wait while staying on the Connect form.
    pub fn cancel_onboarding_oauth(&mut self) {
        if !matches!(self.sync_state, SyncState::WaitingOAuth { .. }) {
            return;
        }
        self.queue_effect(UiEffect::CancelOAuth2Login);
        self.onboarding.use_oauth2 = false;
        self.sync_state = SyncState::Idle;
    }

    /// Start browser OAuth login directly for a provider with built-in credentials.
    pub fn start_onboarding_oauth(&mut self, preset: ProviderPresetId) {
        if self.onboarding.connected || self.sync_state.is_busy() {
            return;
        }
        let defaults = preset_defaults(preset);
        if !defaults.supports_oauth2
            || defaults.auth_url.is_empty()
            || defaults.token_url.is_empty()
            || builtin_oauth_client_id(preset).is_none()
        {
            return;
        }
        self.onboarding.apply_preset(preset);
        self.onboarding.use_oauth2 = true;
        self.onboarding.provider_picker_open = false;
        let submission = self
            .onboarding
            .submission_for_preference(self.settings.oauth_sync_preference);
        self.sync_state = SyncState::Connecting;
        self.queue_effect(UiEffect::StartOAuth2Login(submission));
    }

    /// Open or close the manual provider picker under the email input.
    pub fn toggle_onboarding_provider_picker(&mut self) {
        if self.onboarding_login_busy() {
            return;
        }
        self.onboarding.provider_picker_open = !self.onboarding.provider_picker_open;
    }

    /// Close the manual provider picker.
    pub fn close_onboarding_provider_picker(&mut self) {
        if self.onboarding_login_busy() {
            return;
        }
        self.onboarding.provider_picker_open = false;
    }

    /// Manually apply a provider preset, replacing endpoints and clearing stale secrets.
    pub fn apply_onboarding_preset(&mut self, preset: ProviderPresetId) {
        if self.onboarding_login_busy() {
            return;
        }
        self.onboarding.apply_preset(preset);
        self.onboarding.provider_picker_open = false;
    }

    /// Keeps the provider preset in sync as the email address changes.
    pub fn on_onboarding_email_changed(&mut self) {
        if self.onboarding_login_busy() {
            return;
        }
        let email = self.onboarding.email.text.trim().to_owned();
        let detected = detect_preset_for_email(&email);
        let next = detected.or_else(|| email_domain(&email).map(|_| ProviderPresetId::Custom));
        if let Some(next) = next
            && next != self.onboarding.preset
        {
            self.onboarding.apply_preset(next);
            self.onboarding.provider_picker_open = false;
        }
        self.onboarding.clear_credentials();
    }

    /// Editing a server host invalidates previously typed credentials.
    pub fn on_onboarding_server_changed(&mut self) {
        if self.onboarding_login_busy() {
            return;
        }
        self.onboarding.clear_credentials();
    }

    pub fn set_onboarding_oauth2(&mut self, enabled: bool) {
        if self.onboarding_login_busy() {
            return;
        }
        if enabled && !preset_defaults(self.onboarding.preset).supports_oauth2 {
            return;
        }
        self.onboarding.use_oauth2 = enabled;
    }

    pub fn toggle_onboarding_imap_tls(&mut self) {
        if self.onboarding_login_busy() {
            return;
        }
        self.onboarding.imap_tls = toggled_tls(self.onboarding.imap_tls);
    }

    pub fn toggle_onboarding_smtp_tls(&mut self) {
        if self.onboarding_login_busy() {
            return;
        }
        self.onboarding.smtp_tls = toggled_tls(self.onboarding.smtp_tls);
    }

    /// Whether the form is valid and no login attempt is already in flight.
    pub fn can_submit_onboarding(&self) -> bool {
        !self.onboarding.connected
            && !self.sync_state.is_busy()
            && self.onboarding.validation_error().is_none()
    }

    /// Queue password or OAuth2 login, refusing invalid forms and duplicate submissions.
    pub fn submit_onboarding(&mut self) {
        if !self.can_submit_onboarding() {
            return;
        }
        let submission = self
            .onboarding
            .submission_for_preference(self.settings.oauth_sync_preference);
        self.onboarding.provider_picker_open = false;
        self.sync_state = SyncState::Connecting;
        let effect = if submission.use_oauth2 {
            UiEffect::StartOAuth2Login(submission)
        } else {
            UiEffect::LoginWithPassword(submission)
        };
        self.queue_effect(effect);
    }

    /// Marks the onboarding login as connected after a real `LoginSucceeded`.
    ///
    /// Secrets are cleared, the email address and server settings are retained for display, and
    /// cancellation is disabled because the account now exists.
    pub fn finish_onboarding_login(&mut self) {
        self.onboarding.password = rune::TextEdit::default();
        self.onboarding.oauth_client_secret = rune::TextEdit::default();
        self.onboarding.connected = true;
        self.onboarding.step = OnboardingStep::Connect;
        self.onboarding.can_cancel = false;
        self.onboarding.provider_picker_open = false;
        self.onboarding.step_forward = true;
    }
}

fn toggled_tls(mode: TlsMode) -> TlsMode {
    match mode {
        TlsMode::ImplicitTls => TlsMode::StartTls,
        TlsMode::StartTls => TlsMode::ImplicitTls,
    }
}
