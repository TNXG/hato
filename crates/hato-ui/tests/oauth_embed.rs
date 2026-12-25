use std::path::Path;

use hato_domain::ProviderPresetId;
use hato_ui::AppState;
use hato_ui::model::onboarding::{
    OnboardingForm, builtin_oauth_client_id, builtin_oauth_client_secret,
};

#[test]
fn embedded_oauth_credentials_decrypt_and_populate_provider_defaults() {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../_config.toml");
    if !config.exists() {
        return;
    }
    let google_id = builtin_oauth_client_id(ProviderPresetId::Gmail)
        .expect("Google client id should be embedded from _config.toml");
    assert!(google_id.ends_with(".apps.googleusercontent.com"));
    let google_secret = builtin_oauth_client_secret(ProviderPresetId::Gmail)
        .expect("Google client secret should be embedded from _config.toml");
    assert!(google_secret.starts_with("GOCSPX-"));

    let microsoft_id = builtin_oauth_client_id(ProviderPresetId::Outlook)
        .expect("Microsoft client id should be embedded from _config.toml");
    assert_eq!(microsoft_id.len(), 36);
    assert!(builtin_oauth_client_secret(ProviderPresetId::Outlook).is_none());

    let mut form = OnboardingForm::default();
    assert!(form.use_oauth2);
    assert_eq!(form.oauth_client_id.text, google_id);
    assert_eq!(form.oauth_client_secret.text, google_secret);

    form.apply_preset(ProviderPresetId::Outlook);
    assert!(form.use_oauth2);
    assert_eq!(form.oauth_client_id.text, microsoft_id);
    assert!(form.oauth_client_secret.text.is_empty());

    let mut state = AppState::default();
    state.onboarding.email.text = "someone@gmail.com".to_owned();
    state.on_onboarding_email_changed();
    assert_eq!(state.onboarding.oauth_client_secret.text, google_secret);
}
