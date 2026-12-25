//! Application state and side-effect intents for the hato UI.

pub mod builtin_oauth;
pub mod edits;
pub mod effects;
pub mod lifecycle;
pub mod onboarding;
pub mod onboarding_presets;
pub mod state;

pub use effects::UiEffect;
pub use onboarding::{
    OnboardingForm, OnboardingStep, OnboardingSubmission, PresetDefaults, builtin_oauth_client_id,
    builtin_oauth_client_secret, detect_preset_for_email, preset_defaults, provider_auth_hint,
};
pub use state::{ActiveResize, AppState, Route, SettingsSection, UndoSendToast};
