use hato_domain::{AuthMethod, ProviderPresetId, SyncState};
use hato_ui::model::onboarding::{builtin_oauth_client_id, builtin_oauth_client_secret};
use hato_ui::{Route, UiEffect, view};
use rune::{Env, Runtime};

use crate::helpers::{connect_state, desktop_rt, has_text, settle};
use crate::support::{click, element, live, rect, refresh, type_into};

#[test]
fn desktop_progressive_form_picker_and_preview() {
    let mut rt = desktop_rt(connect_state(true));
    for key in [
        "onboarding-step-connect",
        "onboarding-connect-body",
        "onboarding-email",
        "onboarding-actions",
        "onboarding-cancel",
        "onboarding-submit",
        "onboarding-preview",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    for key in [
        "onboarding-back-appearance",
        "onboarding-password",
        "onboarding-email-match",
        "onboarding-server-fields",
        "onboarding-advanced-toggle",
    ] {
        assert!(!live(&rt, key), "unexpected {key}");
    }
    assert!(element(&rt, "onboarding-submit").disabled);
    assert_eq!(element(&rt, "onboarding-submit").label.as_deref(), Some("连接"));
    assert!(rect(&rt, "onboarding-preview")[0] > rect(&rt, "onboarding-connect-form")[0]);

    type_into(&mut rt, "onboarding-email", "aoi@qq.com");
    refresh(&mut rt);
    assert_eq!(rt.state.onboarding.preset, ProviderPresetId::QqMail);
    assert!(live(&rt, "onboarding-email-match"));
    assert!(live(&rt, "onboarding-password"));
    assert!(live(&rt, "onboarding-auth-hint"));
    assert_eq!(
        element(&rt, "onboarding-preview-status").label.as_deref(),
        Some("连接后，邮件会出现在这里")
    );
    assert!(element(&rt, "onboarding-submit").disabled);
    type_into(&mut rt, "onboarding-password", "code-12345");
    refresh(&mut rt);
    assert!(!element(&rt, "onboarding-submit").disabled);

    click(&mut rt, "onboarding-provider-change");
    settle(&mut rt);
    assert!(live(&rt, "onboarding-provider-picker"));
    for preset in ProviderPresetId::ALL {
        assert!(
            live(&rt, &format!("onboarding-provider-option-{}", preset.as_str())),
            "missing picker option {preset}"
        );
    }
    click(&mut rt, "onboarding-provider-option-outlook");
    settle(&mut rt);
    assert_eq!(rt.state.onboarding.preset, ProviderPresetId::Outlook);
    assert!(!live(&rt, "onboarding-provider-picker"));
    assert!(live(&rt, "onboarding-provider-restore"));
    click(&mut rt, "onboarding-provider-restore");
    settle(&mut rt);
    assert_eq!(rt.state.onboarding.preset, ProviderPresetId::QqMail);
    assert!(!live(&rt, "onboarding-provider-restore"));

    click(&mut rt, "onboarding-cancel");
    assert_eq!(rt.state.active_route, Route::Mail);
}

#[test]
fn custom_server_advanced_display_name_and_submission() {
    let mut state = connect_state(false);
    state.open_onboarding_connect();
    let mut rt = desktop_rt(state);
    assert!(live(&rt, "onboarding-back-appearance"));
    assert!(!live(&rt, "onboarding-cancel"));
    type_into(&mut rt, "onboarding-email", "me@company.org");
    refresh(&mut rt);
    assert_eq!(rt.state.onboarding.preset, ProviderPresetId::Custom);
    assert!(live(&rt, "onboarding-email-unknown"));
    assert!(live(&rt, "onboarding-server-fields"));
    assert!(!live(&rt, "onboarding-display-name"));
    type_into(&mut rt, "onboarding-imap-host", "imap.company.org");
    type_into(&mut rt, "onboarding-smtp-host", "smtp.company.org");
    type_into(&mut rt, "onboarding-password", "secret-9");
    refresh(&mut rt);
    assert!(!element(&rt, "onboarding-submit").disabled);
    click(&mut rt, "onboarding-advanced-toggle");
    settle(&mut rt);
    assert!(live(&rt, "onboarding-more-panel"));
    assert!(live(&rt, "onboarding-display-name"));
    type_into(&mut rt, "onboarding-display-name", "Aoi");
    rt.pointer_move(640.0, 500.0);
    rt.wheel(640.0, 500.0, -400.0);
    settle(&mut rt);
    let imap_before = rt.state.onboarding.imap_tls;
    click(&mut rt, "onboarding-imap-tls");
    assert_ne!(rt.state.onboarding.imap_tls, imap_before);
    let smtp_before = rt.state.onboarding.smtp_tls;
    click(&mut rt, "onboarding-smtp-tls");
    assert_ne!(rt.state.onboarding.smtp_tls, smtp_before);
    refresh(&mut rt);
    click(&mut rt, "onboarding-submit");
    let effects = rt.state.drain_effects();
    let UiEffect::LoginWithPassword(sub) = &effects[0] else {
        panic!("LoginWithPassword expected");
    };
    assert_eq!(sub.display_name, "Aoi");
    assert_eq!(sub.email, "me@company.org");
    assert_eq!(sub.password, "secret-9");
    assert_eq!(sub.server.imap.host, "imap.company.org");
    assert_eq!(sub.server.smtp.host, "smtp.company.org");
    assert_ne!(sub.server.imap.tls, imap_before);
    assert_ne!(sub.server.smtp.tls, smtp_before);
    assert_eq!(rt.state.sync_state, SyncState::Connecting);
    refresh(&mut rt);
    settle(&mut rt);
    assert!(live(&rt, "onboarding-sync-banner"));
    assert!(!live(&rt, "onboarding-email"));
    assert!(!live(&rt, "onboarding-back-appearance"));
    assert_eq!(
        element(&rt, "onboarding-submit").label.as_deref(),
        Some("正在连接…")
    );
    assert!(element(&rt, "onboarding-submit").disabled);
}

#[test]
fn known_provider_oauth_waiting_error_and_duplicate_submit() {
    let mut rt = desktop_rt(connect_state(true));
    let Some(builtin) = builtin_oauth_client_id(ProviderPresetId::Gmail) else {
        assert!(!live(&rt, "onboarding-oauth-gmail"));
        type_into(&mut rt, "onboarding-email", "aoi@gmail.com");
        refresh(&mut rt);
        assert!(live(&rt, "onboarding-password"));
        assert!(!live(&rt, "onboarding-oauth-client-id"));
        return;
    };
    // Direct OAuth quick-login buttons appear immediately under the divider, even before typing email.
    assert!(live(&rt, "onboarding-oauth-section"));
    assert!(live(&rt, "onboarding-oauth-divider"));
    assert!(live(&rt, "onboarding-oauth-gmail"));
    assert!(!live(&rt, "onboarding-mode-switch"));

    // Typing a Gmail address keeps password login ready without hiding the password input.
    type_into(&mut rt, "onboarding-email", "aoi@gmail.com");
    refresh(&mut rt);
    assert_eq!(rt.state.onboarding.preset, ProviderPresetId::Gmail);
    assert!(!live(&rt, "onboarding-mode-switch"));
    assert!(live(&rt, "onboarding-password"));
    assert!(!live(&rt, "onboarding-server-fields"));
    click(&mut rt, "onboarding-advanced-toggle");
    settle(&mut rt);
    assert!(live(&rt, "onboarding-display-name"));
    assert!(live(&rt, "onboarding-server-fields"));
    assert!(live(&rt, "onboarding-imap-host"));
    assert!(live(&rt, "onboarding-imap-port"));
    assert!(live(&rt, "onboarding-smtp-host"));
    assert!(live(&rt, "onboarding-smtp-port"));
    click(&mut rt, "onboarding-advanced-toggle");
    settle(&mut rt);
    assert!(!live(&rt, "onboarding-server-fields"));

    // Clicking the direct Gmail OAuth button starts OAuth2 login immediately.
    click(&mut rt, "onboarding-oauth-gmail");
    let effects = rt.state.drain_effects();
    let UiEffect::StartOAuth2Login(sub) = &effects[0] else {
        panic!("StartOAuth2Login expected");
    };
    assert!(sub.use_oauth2);
    let AuthMethod::OAuth2(oauth) = &sub.server.auth else {
        panic!("OAuth2 auth expected");
    };
    assert_eq!(oauth.client_id, builtin);
    assert_eq!(
        oauth.client_secret.as_deref(),
        builtin_oauth_client_secret(ProviderPresetId::Gmail)
    );
    assert!(!oauth.scopes.is_empty());

    rt.state.sync_state = SyncState::WaitingOAuth {
        auth_url: "https://accounts.example.org/auth".to_owned(),
    };
    refresh(&mut rt);
    settle(&mut rt);
    assert_eq!(
        element(&rt, "onboarding-sync-banner").label.as_deref(),
        Some("等待浏览器授权…")
    );
    assert!(!live(&rt, "onboarding-email"));
    assert!(!live(&rt, "onboarding-oauth-gmail"));
    assert!(!live(&rt, "onboarding-oauth-client-id"));
    assert!(live(&rt, "onboarding-cancel-oauth"));
    click(&mut rt, "onboarding-cancel-oauth");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::CancelOAuth2Login]);
    assert_eq!(rt.state.sync_state, SyncState::Idle);
    assert!(!rt.state.onboarding.use_oauth2);
    assert_eq!(rt.state.active_route, Route::Onboarding);
    refresh(&mut rt);
    assert!(live(&rt, "onboarding-email"));
    assert!(live(&rt, "onboarding-oauth-gmail"));
    assert!(!live(&rt, "onboarding-oauth-client-id"));

    // Direct OAuth also works without pre-filling any email address.
    let mut fresh = desktop_rt(connect_state(true));
    assert!(live(&fresh, "onboarding-oauth-gmail"));
    click(&mut fresh, "onboarding-oauth-gmail");
    let effects = fresh.state.drain_effects();
    assert!(matches!(&effects[0], UiEffect::StartOAuth2Login(sub) if sub.email.is_empty() && sub.use_oauth2));
    assert_eq!(fresh.state.sync_state, SyncState::Connecting);
    click(&mut fresh, "onboarding-oauth-gmail");
    assert!(fresh.state.drain_effects().is_empty());

    // Error recovery re-enables OAuth quick-login and password form.
    fresh.state.sync_state = SyncState::Error("连接被拒绝".to_owned());
    refresh(&mut fresh);
    settle(&mut fresh);
    assert!(element(&fresh, "onboarding-sync-banner")
        .label
        .as_deref()
        .unwrap()
        .contains("连接被拒绝"));
    assert!(live(&fresh, "onboarding-email"));
    assert!(live(&fresh, "onboarding-oauth-gmail"));
    click(&mut fresh, "onboarding-oauth-gmail");
    assert_eq!(fresh.state.drain_effects().len(), 1);
    assert_eq!(fresh.state.sync_state, SyncState::Connecting);

    let mut state = connect_state(true);
    state.onboarding.email.text = "aoi@gmail.com".to_owned();
    state.on_onboarding_email_changed();
    state.finish_onboarding_login();
    state.sync_state = SyncState::Syncing {
        detail: "收件箱 3/9".to_owned(),
    };
    let rt = desktop_rt(state);
    assert!(has_text(&rt, "收件箱 3/9"));
}

#[test]
fn desktop_layout_keeps_form_and_preview_inside_960x640() {
    let mut rt = Runtime::new(connect_state(true), view, (960.0, 640.0), Env::new(false, 1.0));
    rt.frame(0.0);
    let form = rect(&rt, "onboarding-connect-form");
    let preview = rect(&rt, "onboarding-preview");
    assert!(form[0] >= 0.0 && form[0] + form[2] <= 960.0);
    assert!(preview[0] + preview[2] <= 960.0);
    assert!(preview[0] > form[0]);
    assert!(preview[2] >= 180.0);
}
