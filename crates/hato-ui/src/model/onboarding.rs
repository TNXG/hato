//! Onboarding form state, provider presets, and submission payloads for account login.
use hato_domain::{
    AccountServerConfig, AuthMethod, ImapConfig, OAuth2Config, OAuthSyncPreference,
    ProviderPresetId, SmtpConfig, TlsMode,
};
use rune::TextEdit;

mod flow;
mod validation;

pub use crate::model::onboarding_presets::{
    PresetDefaults, builtin_oauth_client_id, builtin_oauth_client_secret, credential_field,
    detect_preset_for_email, preset_defaults, preset_detect_note, preset_monogram, preset_tagline,
    provider_auth_hint,
};
pub use validation::{email_domain, is_valid_email};

/// Progressive onboarding step inside the login flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnboardingStep {
    /// Step 0: first-launch product welcome showcase.
    #[default]
    Welcome,
    /// Step 1: appearance setup (theme and density).
    Appearance,
    /// Step 2: email-first account connection.
    Connect,
}

/// Plain-data login request handed to the host controller for password or OAuth2 sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnboardingSubmission {
    pub display_name: String,
    pub email: String,
    pub password: String,
    pub server: AccountServerConfig,
    pub use_oauth2: bool,
}

/// Replaces a `TextEdit` value while keeping the caret at the end.
pub fn set_edit_text(edit: &mut TextEdit, value: impl Into<String>) {
    let text = value.into();
    edit.anchor = text.len();
    edit.focus = text.len();
    edit.text = text;
}

/// Editable onboarding form with real Rune `TextEdit` buffers.
#[derive(Debug, Clone, PartialEq)]
pub struct OnboardingForm {
    pub preset: ProviderPresetId,
    pub use_oauth2: bool,
    pub display_name: TextEdit,
    pub email: TextEdit,
    pub password: TextEdit,
    pub imap_host: TextEdit,
    pub imap_port: TextEdit,
    pub imap_tls: TlsMode,
    pub smtp_host: TextEdit,
    pub smtp_port: TextEdit,
    pub smtp_tls: TlsMode,
    pub oauth_client_id: TextEdit,
    pub oauth_client_secret: TextEdit,
    pub show_advanced: bool,
    pub provider_picker_open: bool,
    pub connected: bool,
    pub can_cancel: bool,
    pub step: OnboardingStep,
    pub step_forward: bool,
}

impl Default for OnboardingForm {
    fn default() -> Self {
        let mut form = Self {
            preset: ProviderPresetId::Gmail,
            use_oauth2: false,
            display_name: TextEdit::default(),
            email: TextEdit::default(),
            password: TextEdit::default(),
            imap_host: TextEdit::default(),
            imap_port: TextEdit::default(),
            imap_tls: TlsMode::ImplicitTls,
            smtp_host: TextEdit::default(),
            smtp_port: TextEdit::default(),
            smtp_tls: TlsMode::ImplicitTls,
            oauth_client_id: TextEdit::default(),
            oauth_client_secret: TextEdit::default(),
            show_advanced: false,
            provider_picker_open: false,
            connected: false,
            can_cancel: false,
            step: OnboardingStep::Welcome,
            step_forward: true,
        };
        form.apply_preset(ProviderPresetId::Gmail);
        form
    }
}

impl OnboardingForm {
    /// Fills hosts, ports, TLS, and OAuth2/built-in client settings from `preset`.
    ///
    /// Changing to a different server target clears any previously typed credentials so they are
    /// never submitted to a new host.
    pub fn apply_preset(&mut self, preset: ProviderPresetId) {
        let defaults = preset_defaults(preset);
        let target_changed = self.preset != preset
            || self.imap_host.text != defaults.imap_host
            || self.smtp_host.text != defaults.smtp_host;
        self.preset = preset;
        set_edit_text(&mut self.imap_host, defaults.imap_host);
        set_edit_text(&mut self.imap_port, defaults.imap_port.to_string());
        self.imap_tls = defaults.imap_tls;
        set_edit_text(&mut self.smtp_host, defaults.smtp_host);
        set_edit_text(&mut self.smtp_port, defaults.smtp_port.to_string());
        self.smtp_tls = defaults.smtp_tls;
        let builtin_id = builtin_oauth_client_id(preset);
        let builtin_secret = builtin_oauth_client_secret(preset);
        set_edit_text(&mut self.oauth_client_id, builtin_id.unwrap_or(""));
        self.use_oauth2 = false;
        if target_changed {
            self.clear_credentials();
        }
        if let Some(secret) = builtin_secret {
            set_edit_text(&mut self.oauth_client_secret, secret);
        }
    }

    /// Clears secret inputs while keeping the account address and server configuration.
    ///
    /// Embedded OAuth client secrets are application configuration rather than user input,
    /// so they are restored after clearing.
    pub fn clear_credentials(&mut self) {
        self.password = TextEdit::default();
        self.oauth_client_secret = TextEdit::default();
        if let Some(secret) = builtin_oauth_client_secret(self.preset) {
            set_edit_text(&mut self.oauth_client_secret, secret);
        }
    }

    /// Builds the plain-data submission for password or OAuth2 login.
    ///
    /// Callers validate the form first; invalid port buffers fall back to preset defaults here
    /// so no out-of-range endpoint can reach the host controller.
    pub fn submission(&self) -> OnboardingSubmission {
        self.submission_for_preference(OAuthSyncPreference::Auto)
    }

    /// Builds a submission whose OAuth scopes match the selected sync preference.
    pub fn submission_for_preference(
        &self,
        preference: OAuthSyncPreference,
    ) -> OnboardingSubmission {
        let defaults = preset_defaults(self.preset);
        let email = self.email.text.trim().to_owned();
        let imap_port = parse_port(&self.imap_port.text).unwrap_or(defaults.imap_port);
        let smtp_port = parse_port(&self.smtp_port.text).unwrap_or(defaults.smtp_port);
        let auth = if self.use_oauth2 {
            let secret = self.oauth_client_secret.text.trim();
            AuthMethod::OAuth2(OAuth2Config {
                provider_id: self.preset.as_str().to_owned(),
                auth_url: defaults.auth_url.to_owned(),
                token_url: defaults.token_url.to_owned(),
                client_id: self.oauth_client_id.text.trim().to_owned(),
                client_secret: (!secret.is_empty()).then(|| secret.to_owned()),
                scopes: crate::model::onboarding_presets::oauth_scopes_for_preference(
                    self.preset,
                    preference,
                )
                .into_iter()
                .map(str::to_owned)
                .collect(),
            })
        } else {
            AuthMethod::Password
        };
        let server = AccountServerConfig {
            username: email.clone(),
            imap: ImapConfig {
                host: self.imap_host.text.trim().to_owned(),
                port: imap_port,
                tls: self.imap_tls,
            },
            smtp: SmtpConfig {
                host: self.smtp_host.text.trim().to_owned(),
                port: smtp_port,
                tls: self.smtp_tls,
            },
            auth,
        };
        OnboardingSubmission {
            display_name: self.display_name.text.trim().to_owned(),
            email,
            password: self.password.text.clone(),
            server,
            use_oauth2: self.use_oauth2,
        }
    }
}

fn parse_port(text: &str) -> Option<u16> {
    validation::parse_port(text)
}
