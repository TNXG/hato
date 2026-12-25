mod support;
use hato_domain::{ProviderPresetId, SyncState};
use hato_ui::model::onboarding::{
    OnboardingForm, OnboardingStep, credential_field, detect_preset_for_email, email_domain,
    is_valid_email, preset_defaults, preset_detect_note, provider_auth_hint, set_edit_text,
};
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

#[test]
fn email_detection_auth_hints_and_defaults_cover_all_providers() {
    let cases = [
        ("a@gmail.com", Some(ProviderPresetId::Gmail)),
        ("a@googlemail.com", Some(ProviderPresetId::Gmail)),
        ("a@outlook.com", Some(ProviderPresetId::Outlook)),
        ("a@hotmail.com", Some(ProviderPresetId::Outlook)),
        ("a@live.com", Some(ProviderPresetId::Outlook)),
        ("a@msn.com", Some(ProviderPresetId::Outlook)),
        ("a@fastmail.com", Some(ProviderPresetId::Fastmail)),
        ("a@icloud.com", Some(ProviderPresetId::ICloud)),
        ("a@me.com", Some(ProviderPresetId::ICloud)),
        ("a@mac.com", Some(ProviderPresetId::ICloud)),
        ("a@qq.com", Some(ProviderPresetId::QqMail)),
        ("a@foxmail.com", Some(ProviderPresetId::QqMail)),
        ("a@163.com", Some(ProviderPresetId::Netease163)),
        ("a@126.com", Some(ProviderPresetId::Netease163)),
        ("a@yeah.net", Some(ProviderPresetId::Netease163)),
        ("not-an-email", None),
        ("a@example.org", None),
    ];
    for (email, expected) in cases {
        assert_eq!(detect_preset_for_email(email), expected, "{email}");
    }
    assert!(is_valid_email("aoi@gmail.com"));
    assert!(is_valid_email("a+tag@sub.example.org"));
    assert!(!is_valid_email("not-an-email"));
    assert!(!is_valid_email("a@b"));
    assert!(!is_valid_email("a b@c.com"));
    assert!(!is_valid_email("a@.com"));
    assert_eq!(email_domain(" a@qq.com "), Some("qq.com"));
    assert_eq!(email_domain("not-an-email"), None);

    assert!(provider_auth_hint(ProviderPresetId::QqMail, false, false).contains("16 位授权码"));
    assert!(provider_auth_hint(ProviderPresetId::Netease163, false, false).contains("授权密码"));
    assert!(provider_auth_hint(ProviderPresetId::ICloud, false, false).contains("App 专用密码"));
    assert!(provider_auth_hint(ProviderPresetId::Gmail, false, false).contains("应用专用密码"));
    assert!(provider_auth_hint(ProviderPresetId::Gmail, true, false).contains("应用专用密码"));
    assert!(provider_auth_hint(ProviderPresetId::Gmail, true, true).contains("浏览器"));
    assert!(provider_auth_hint(ProviderPresetId::Outlook, true, false).contains("应用密码"));
    assert!(provider_auth_hint(ProviderPresetId::Fastmail, false, false).contains("应用密码"));
    assert!(provider_auth_hint(ProviderPresetId::Custom, false, false).contains("IMAP"));
    for preset in ProviderPresetId::ALL {
        for use_oauth2 in [false, true] {
            for has_builtin in [false, true] {
                let hint = provider_auth_hint(preset, use_oauth2, has_builtin);
                assert!(!hint.contains("内置"), "internal hint leaked: {hint}");
                assert!(!hint.contains("当前构建"), "build hint leaked: {hint}");
                assert!(!hint.contains('·'), "middot separator leaked: {hint}");
            }
        }
    }
    assert_eq!(credential_field(ProviderPresetId::QqMail).0, "授权码");
    assert_eq!(credential_field(ProviderPresetId::ICloud).0, "App 专用密码");
    assert!(preset_detect_note(ProviderPresetId::QqMail).contains("授权码"));
    assert!(preset_detect_note(ProviderPresetId::Custom).contains("服务器"));

    let form = OnboardingForm::default();
    assert_eq!(form.step, OnboardingStep::Welcome);
    assert!(form.step_forward);
    assert!(!form.connected);
    assert!(!form.provider_picker_open);
    assert_eq!(form.preset, ProviderPresetId::Gmail);
    assert_eq!(form.imap_host.text, "imap.gmail.com");
    assert!(!form.use_oauth2);
    for preset in ProviderPresetId::ALL {
        assert!(!preset_defaults(preset).label.is_empty());
    }
    let oauth_support = [
        ProviderPresetId::Gmail,
        ProviderPresetId::Outlook,
        ProviderPresetId::Fastmail,
        ProviderPresetId::ICloud,
    ]
    .map(|preset| preset_defaults(preset).supports_oauth2);
    assert_eq!(oauth_support, [true, true, true, false]);

    let mut state = AppState::default();
    state.onboarding.show_advanced = true;
    state.onboarding.step = OnboardingStep::Appearance;
    state.onboarding.connected = true;
    state.onboarding.provider_picker_open = true;
    set_edit_text(&mut state.onboarding.password, "old-secret");
    state.sync_state = SyncState::Error("old".to_owned());
    state.open_onboarding(false);
    assert_eq!(state.onboarding.step, OnboardingStep::Welcome);
    assert!(state.onboarding.step_forward);
    assert!(!state.onboarding.show_advanced);
    assert!(!state.onboarding.connected);
    assert!(!state.onboarding.provider_picker_open);
    assert_eq!(state.onboarding.password.text, "");
    assert_eq!(state.sync_state, SyncState::Idle);
    state.open_onboarding(true);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    state.start_onboarding_setup();
    assert_eq!(state.onboarding.step, OnboardingStep::Appearance);
    assert!(state.onboarding.step_forward);
}

#[test]
fn email_changes_auto_match_known_domains_and_fall_back_to_custom() {
    let mut state = connect_state(true);
    set_email(&mut state, "aoi@qq.com");
    assert_eq!(state.onboarding.preset, ProviderPresetId::QqMail);
    assert_eq!(state.onboarding.imap_host.text, "imap.qq.com");
    assert!(!state.onboarding.use_oauth2);

    set_email(&mut state, "me@company.org");
    assert_eq!(state.onboarding.preset, ProviderPresetId::Custom);
    assert_eq!(state.onboarding.imap_host.text, "");
    assert_eq!(state.onboarding.smtp_host.text, "");

    set_email(&mut state, "a@gmail.com");
    assert_eq!(state.onboarding.preset, ProviderPresetId::Gmail);
    assert_eq!(state.onboarding.imap_host.text, "imap.gmail.com");

    set_email(&mut state, "not-an-email");
    assert_eq!(state.onboarding.preset, ProviderPresetId::Gmail);
    assert!(!state.onboarding.shows_credentials());

    state.apply_onboarding_preset(ProviderPresetId::Outlook);
    assert_eq!(state.onboarding.preset, ProviderPresetId::Outlook);
    assert_eq!(state.onboarding.smtp_port.text, "587");
    assert!(!state.onboarding.provider_picker_open);
}

#[test]
fn navigation_steps_reset_guards_and_cancel_behavior() {
    let mut state = AppState::default();
    assert_eq!(state.onboarding.step, OnboardingStep::Welcome);
    state.open_onboarding(false);
    assert_eq!(state.active_route, Route::Onboarding);
    assert!(!state.onboarding.can_cancel);
    state.start_onboarding_setup();
    assert_eq!(state.onboarding.step, OnboardingStep::Appearance);
    state.open_onboarding_connect();
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert!(state.onboarding.step_forward);
    state.back_to_onboarding_appearance();
    assert_eq!(state.onboarding.step, OnboardingStep::Appearance);
    assert!(!state.onboarding.step_forward);
    state.back_to_onboarding_welcome();
    assert_eq!(state.onboarding.step, OnboardingStep::Welcome);
    assert!(!state.onboarding.step_forward);

    state.open_onboarding(true);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert!(state.onboarding.can_cancel);
    assert!(!state.onboarding_login_busy());
    assert!(state.can_cancel_onboarding_now());
    state.back_to_onboarding_welcome();
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    state.back_to_onboarding_appearance();
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    state.cancel_onboarding();
    assert_eq!(state.active_route, Route::Mail);

    let mut state = connect_state(false);
    state.cancel_onboarding();
    assert_eq!(state.active_route, Route::Onboarding);

    let mut state = connect_state(true);
    state.onboarding.connected = true;
    set_edit_text(&mut state.onboarding.password, "secret");
    state.sync_state = SyncState::WaitingOAuth {
        auth_url: "https://accounts.example.org/auth".to_owned(),
    };
    state.cancel_onboarding_oauth();
    assert_eq!(state.active_route, Route::Onboarding);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert_eq!(state.sync_state, SyncState::Idle);
    assert_eq!(state.drain_effects(), vec![UiEffect::CancelOAuth2Login]);

    state.sync_state = SyncState::WaitingOAuth {
        auth_url: "https://accounts.example.org/auth".to_owned(),
    };
    assert!(state.can_cancel_onboarding_now());
    state.cancel_onboarding();
    assert_eq!(state.active_route, Route::Mail);
    assert!(!state.onboarding.connected);
    assert_eq!(state.onboarding.password.text, "");
    assert_eq!(state.drain_effects(), vec![UiEffect::CancelOAuth2Login]);
}
