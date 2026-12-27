use hato_domain::{AuthMethod, OAuthSyncPreference, ProviderPresetId, SyncState};
use hato_ui::model::onboarding::{OnboardingForm, OnboardingStep, set_edit_text};
use hato_ui::{AppState, Route, UiEffect};

fn connect_state(can_cancel: bool) -> AppState {
    let mut state = AppState::default();
    state.open_onboarding(can_cancel);
    state
}

fn set_email(state: &mut AppState, email: &str) {
    set_edit_text(&mut state.onboarding.email, email);
    state.on_onboarding_email_changed();
}

fn valid_gmail(can_cancel: bool) -> AppState {
    let mut state = connect_state(can_cancel);
    set_email(&mut state, "aoi@gmail.com");
    state.set_onboarding_oauth2(false);
    set_edit_text(&mut state.onboarding.password, "app-password");
    state
}

#[test]
fn validation_blocks_bad_email_credentials_ports_and_duplicates() {
    let mut state = connect_state(true);
    set_email(&mut state, "not-an-email");
    assert!(state.onboarding.email_error().is_some());
    assert!(!state.can_submit_onboarding());
    state.submit_onboarding();
    assert!(state.drain_effects().is_empty());
    assert_eq!(state.sync_state, SyncState::Idle);

    set_email(&mut state, "aoi@gmail.com");
    state.set_onboarding_oauth2(false);
    assert!(state.onboarding.email_error().is_none());
    assert!(state.onboarding.validation_error().is_some());
    state.submit_onboarding();
    assert!(state.drain_effects().is_empty());

    set_edit_text(&mut state.onboarding.imap_port, "70000");
    set_edit_text(&mut state.onboarding.password, "app-password");
    assert!(state.onboarding.imap_port_error().is_some());
    assert!(!state.can_submit_onboarding());
    state.submit_onboarding();
    assert!(state.drain_effects().is_empty());
    set_edit_text(&mut state.onboarding.imap_port, "abc");
    assert!(state.onboarding.imap_port_error().is_some());
    set_edit_text(&mut state.onboarding.imap_port, "993");
    set_edit_text(&mut state.onboarding.smtp_port, "0");
    assert!(state.onboarding.smtp_port_error().is_some());
    assert!(!state.can_submit_onboarding());
    set_edit_text(&mut state.onboarding.smtp_port, "465");
    assert!(state.can_submit_onboarding());

    set_edit_text(&mut state.onboarding.imap_host, "imap.other.example");
    state.on_onboarding_server_changed();
    assert_eq!(state.onboarding.password.text, "");
    assert!(!state.can_submit_onboarding());

    set_edit_text(&mut state.onboarding.password, "app-password");
    state.submit_onboarding();
    assert_eq!(state.sync_state, SyncState::Connecting);
    let first = state.drain_effects();
    assert_eq!(first.len(), 1);
    assert!(matches!(&first[0], UiEffect::LoginWithPassword(sub)
        if sub.email == "aoi@gmail.com" && sub.password == "app-password"));
    state.submit_onboarding();
    assert!(state.drain_effects().is_empty());

    state.sync_state = SyncState::Error("连接被拒绝".to_owned());
    assert!(state.can_submit_onboarding());
    state.submit_onboarding();
    assert_eq!(state.drain_effects().len(), 1);

    state.sync_state = SyncState::Idle;
    state.set_onboarding_oauth2(true);
    assert!(state.onboarding.use_oauth2);
    set_edit_text(&mut state.onboarding.oauth_client_id, "");
    assert!(state.onboarding.validation_error().is_some());
    set_edit_text(&mut state.onboarding.oauth_client_id, "client-123");
    set_edit_text(&mut state.onboarding.oauth_client_secret, "secret-9");
    assert!(state.can_submit_onboarding());
}

#[test]
fn switching_provider_or_host_never_reuses_old_credentials() {
    let mut state = valid_gmail(true);
    assert!(state.can_submit_onboarding());
    state.apply_onboarding_preset(ProviderPresetId::Outlook);
    assert_eq!(state.onboarding.preset, ProviderPresetId::Outlook);
    assert_eq!(state.onboarding.password.text, "");
    state.set_onboarding_oauth2(false);
    assert!(!state.can_submit_onboarding());
    state.submit_onboarding();
    assert!(state.drain_effects().is_empty());

    let mut state = valid_gmail(true);
    state.onboarding.imap_host.text = "imap.other.example".to_owned();
    state.on_onboarding_server_changed();
    assert_eq!(state.onboarding.password.text, "");
    assert!(!state.can_submit_onboarding());

    let mut state = valid_gmail(true);
    set_edit_text(&mut state.onboarding.password, "old-secret");
    state.apply_onboarding_preset(ProviderPresetId::Gmail);
    assert_eq!(state.onboarding.password.text, "old-secret");
    set_email(&mut state, "other@gmail.com");
    assert_eq!(state.onboarding.password.text, "");
}

#[test]
fn oauth_submission_finish_and_connected_reset() {
    let mut state = valid_gmail(true);
    state.set_onboarding_oauth2(true);
    set_edit_text(&mut state.onboarding.oauth_client_id, "client-123");
    set_edit_text(&mut state.onboarding.oauth_client_secret, "secret-9");
    state.submit_onboarding();
    let effects = state.drain_effects();
    let UiEffect::StartOAuth2Login(sub) = &effects[0] else {
        panic!("StartOAuth2Login expected");
    };
    assert!(sub.use_oauth2);
    let AuthMethod::OAuth2(oauth) = &sub.server.auth else {
        panic!("OAuth2 auth expected");
    };
    assert_eq!(oauth.client_id, "client-123");
    assert_eq!(oauth.client_secret.as_deref(), Some("secret-9"));

    state.sync_state = SyncState::Syncing {
        detail: "收件箱 12/40".to_owned(),
    };
    state.finish_onboarding_login();
    assert!(state.onboarding.connected);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert!(!state.onboarding.can_cancel);
    assert_eq!(state.onboarding.email.text, "aoi@gmail.com");
    assert_eq!(state.onboarding.password.text, "");
    assert_eq!(state.onboarding.oauth_client_secret.text, "");
    assert_eq!(
        state.sync_state,
        SyncState::Syncing {
            detail: "收件箱 12/40".to_owned()
        }
    );
    assert!(!state.can_submit_onboarding());
    state.submit_onboarding();
    assert!(state.drain_effects().is_empty());
    state.back_to_onboarding_appearance();
    state.back_to_onboarding_welcome();
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);

    state.open_onboarding(true);
    assert!(!state.onboarding.connected);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert!(state.onboarding.can_cancel);
}

#[test]
fn busy_connecting_blocks_exit_back_navigation_and_edits() {
    let mut state = valid_gmail(true);
    state.submit_onboarding();
    state.drain_effects();
    assert_eq!(state.sync_state, SyncState::Connecting);
    assert!(state.onboarding_login_busy());
    assert!(!state.can_cancel_onboarding_now());
    state.cancel_onboarding();
    assert_eq!(state.active_route, Route::Onboarding);
    assert_eq!(state.sync_state, SyncState::Connecting);
    state.back_to_onboarding_appearance();
    state.back_to_onboarding_welcome();
    state.start_onboarding_setup();
    state.open_onboarding_connect();
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);

    set_email(&mut state, "other@gmail.com");
    state.apply_onboarding_preset(ProviderPresetId::Outlook);
    state.set_onboarding_oauth2(true);
    state.on_onboarding_server_changed();
    let tls = state.onboarding.imap_tls;
    state.toggle_onboarding_imap_tls();
    state.toggle_onboarding_smtp_tls();
    assert_eq!(state.onboarding.password.text, "app-password");
    assert_eq!(state.onboarding.preset, ProviderPresetId::Gmail);
    assert!(!state.onboarding.use_oauth2);
    assert_eq!(state.onboarding.imap_tls, tls);
    state.submit_onboarding();
    assert!(state.drain_effects().is_empty());

    state.sync_state = SyncState::Syncing {
        detail: "收件箱 1/5".to_owned(),
    };
    assert!(!state.can_cancel_onboarding_now());
    state.cancel_onboarding();
    assert_eq!(state.active_route, Route::Onboarding);

    state.sync_state = SyncState::WaitingOAuth {
        auth_url: "https://accounts.example.org/auth".to_owned(),
    };
    state.back_to_onboarding_appearance();
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert!(state.can_cancel_onboarding_now());
    state.cancel_onboarding();
    assert_eq!(state.active_route, Route::Mail);
    assert_eq!(state.drain_effects(), vec![UiEffect::CancelOAuth2Login]);
}

#[test]
fn first_launch_busy_blocks_back_but_error_recovers_in_place() {
    let mut state = valid_gmail(false);
    state.open_onboarding_connect();
    state.submit_onboarding();
    state.drain_effects();
    state.back_to_onboarding_appearance();
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    state.sync_state = SyncState::Error("连接被拒绝".to_owned());
    assert!(!state.onboarding_login_busy());
    assert!(state.can_submit_onboarding());
    set_email(&mut state, "aoi@qq.com");
    assert_eq!(state.onboarding.preset, ProviderPresetId::QqMail);
    assert_eq!(state.onboarding.password.text, "");
    set_edit_text(&mut state.onboarding.password, "code");
    state.back_to_onboarding_appearance();
    assert_eq!(state.onboarding.step, OnboardingStep::Appearance);
    state.open_onboarding_connect();
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
}

#[test]
fn outlook_oauth_requests_only_the_selected_resource_scopes() {
    let mut form = OnboardingForm::default();
    form.apply_preset(ProviderPresetId::Outlook);
    form.use_oauth2 = true;
    set_edit_text(&mut form.email, "aoi@outlook.com");
    set_edit_text(&mut form.oauth_client_id, "client-id");
    let scopes = |preference| {
        let submission = form.submission_for_preference(preference);
        let AuthMethod::OAuth2(oauth) = submission.server.auth else {
            panic!("OAuth2 auth expected");
        };
        oauth.scopes
    };
    let graph = scopes(OAuthSyncPreference::Auto);
    assert!(graph.contains(&"https://graph.microsoft.com/Mail.ReadWrite".to_owned()));
    assert!(graph.contains(&"https://graph.microsoft.com/Mail.Send".to_owned()));
    assert!(!graph.iter().any(|scope| scope.contains("outlook.office.com")));

    let imap = scopes(OAuthSyncPreference::ImapSmtp);
    assert!(imap.contains(&"https://outlook.office.com/IMAP.AccessAsUser.All".to_owned()));
    assert!(imap.contains(&"https://outlook.office.com/SMTP.Send".to_owned()));
    assert!(!imap.iter().any(|scope| scope.contains("graph.microsoft.com")));

    let http = scopes(OAuthSyncPreference::Http);
    assert!(http.contains(&"https://graph.microsoft.com/Mail.ReadWrite".to_owned()));
    assert!(!http.iter().any(|scope| scope.contains("outlook.office.com")));
}
