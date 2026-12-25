use hato_domain::SyncState;
use hato_ui::model::onboarding::set_edit_text;
use hato_ui::{AppState, Route, UiEffect};

use crate::helpers::{connect_state, desktop_rt, has_text, mobile_rt, settle};
use crate::support::{click, element, live, rect, refresh, type_into};

#[test]
fn sync_banners_and_connected_state_allow_entering_inbox() {
    let mut state = connect_state(false);
    state.open_onboarding_connect();
    set_edit_text(&mut state.onboarding.email, "aoi@gmail.com");
    state.on_onboarding_email_changed();
    set_edit_text(&mut state.onboarding.password, "app-password");
    state.sync_state = SyncState::Syncing {
        detail: "收件箱 42/100".to_owned(),
    };
    let rt = desktop_rt(state);
    assert_eq!(
        element(&rt, "onboarding-sync-banner").label.as_deref(),
        Some("正在同步邮件…")
    );
    assert!(has_text(&rt, "收件箱 42/100"));
    assert!(!live(&rt, "onboarding-email"));
    assert!(element(&rt, "onboarding-submit").disabled);
    assert_eq!(
        element(&rt, "onboarding-submit").label.as_deref(),
        Some("正在同步…")
    );

    let mut state = connect_state(true);
    set_edit_text(&mut state.onboarding.email, "aoi@gmail.com");
    state.on_onboarding_email_changed();
    set_edit_text(&mut state.onboarding.password, "app-password");
    state.sync_state = SyncState::Connecting;
    state.finish_onboarding_login();
    state.sync_state = SyncState::Error("同步失败".to_owned());
    let mut rt = desktop_rt(state);
    for key in [
        "onboarding-email",
        "onboarding-password",
        "onboarding-back-appearance",
        "onboarding-cancel",
    ] {
        assert!(!live(&rt, key), "form key still visible: {key}");
    }
    assert!(live(&rt, "onboarding-connected"));
    assert_eq!(
        element(&rt, "onboarding-connected-status").label.as_deref(),
        Some("同步遇到问题")
    );
    assert!(has_text(&rt, "同步失败"));
    assert!(!element(&rt, "onboarding-enter-mail").disabled);
    click(&mut rt, "onboarding-enter-mail");
    assert_eq!(rt.state.active_route, Route::Mail);

    let mut state = connect_state(true);
    set_edit_text(&mut state.onboarding.email, "aoi@gmail.com");
    state.on_onboarding_email_changed();
    state.finish_onboarding_login();
    state.sync_state = SyncState::Syncing {
        detail: "收件箱 12/40".to_owned(),
    };
    let rt = desktop_rt(state);
    assert_eq!(
        element(&rt, "onboarding-connected-status").label.as_deref(),
        Some("正在同步邮件…")
    );
    assert!(has_text(&rt, "收件箱 12/40"));
    assert!(!element(&rt, "onboarding-enter-mail").disabled);
}

#[test]
fn mobile_single_column_scrolls_without_preview_or_duplicate_cancel() {
    let mut rt = mobile_rt(connect_state(true));
    for key in [
        "onboarding-step-connect",
        "onboarding-connect-body",
        "onboarding-email",
        "onboarding-actions",
        "onboarding-submit",
        "onboarding-mobile-cancel",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    for key in ["onboarding-preview", "onboarding-cancel"] {
        assert!(!live(&rt, key), "unexpected {key}");
    }
    assert_eq!(rect(&rt, "onboarding-submit")[3], 44.0);
    if hato_ui::model::onboarding::builtin_oauth_client_id(hato_domain::ProviderPresetId::Gmail)
        .is_some()
    {
        assert!(rect(&rt, "onboarding-oauth-gmail")[3] >= 44.0);
    }
    let body = rect(&rt, "onboarding-connect-body");
    assert!(body[0] >= 0.0 && body[0] + body[2] <= 390.0);
    type_into(&mut rt, "onboarding-email", "aoi@qq.com");
    refresh(&mut rt);
    assert!(live(&rt, "onboarding-password"));
    assert!(rect(&rt, "onboarding-email")[3] >= 44.0);
    assert!(rect(&rt, "onboarding-password")[3] >= 44.0);
    click(&mut rt, "onboarding-provider-change");
    settle(&mut rt);
    for preset in hato_domain::ProviderPresetId::ALL {
        let key = format!("onboarding-provider-option-{}", preset.as_str());
        assert!(rect(&rt, &key)[3] >= 44.0, "{key} touch target");
    }
    click(&mut rt, "onboarding-provider-option-qq_mail");
    settle(&mut rt);
    type_into(&mut rt, "onboarding-password", "code-12345");
    refresh(&mut rt);
    assert!(!element(&rt, "onboarding-submit").disabled);
    assert!(!live(&rt, "onboarding-preview"));
    click(&mut rt, "onboarding-mobile-cancel");
    assert_eq!(rt.state.active_route, Route::Mail);

    let mut state = connect_state(false);
    state.open_onboarding_connect();
    let rt = mobile_rt(state);
    assert!(live(&rt, "onboarding-back-appearance"));
    assert_eq!(rect(&rt, "onboarding-back-appearance")[3], 44.0);
    assert_eq!(rect(&rt, "onboarding-submit")[3], 44.0);
    assert!(!live(&rt, "onboarding-mobile-cancel"));
    assert!(!live(&rt, "onboarding-cancel"));

    let mut state = connect_state(true);
    set_edit_text(&mut state.onboarding.email, "aoi@qq.com");
    state.on_onboarding_email_changed();
    state.finish_onboarding_login();
    state.sync_state = SyncState::Error("同步失败".to_owned());
    let mut rt = mobile_rt(state);
    assert!(live(&rt, "onboarding-connected"));
    assert!(live(&rt, "onboarding-enter-mail"));
    assert!(!live(&rt, "onboarding-preview"));
    assert!(!element(&rt, "onboarding-enter-mail").disabled);
    click(&mut rt, "onboarding-enter-mail");
    assert_eq!(rt.state.active_route, Route::Mail);
}

#[test]
fn busy_state_freezes_form_and_disables_exit_until_error_recovers() {
    let mut rt = desktop_rt(connect_state(true));
    type_into(&mut rt, "onboarding-email", "aoi@qq.com");
    refresh(&mut rt);
    type_into(&mut rt, "onboarding-password", "code-12345");
    refresh(&mut rt);
    click(&mut rt, "onboarding-submit");
    assert_eq!(rt.state.sync_state, SyncState::Connecting);
    assert_eq!(rt.state.drain_effects().len(), 1);
    refresh(&mut rt);
    settle(&mut rt);
    for key in [
        "onboarding-email",
        "onboarding-password",
        "onboarding-provider-change",
        "onboarding-advanced-toggle",
    ] {
        assert!(!live(&rt, key), "busy state kept editable/actionable {key}");
    }
    assert!(live(&rt, "onboarding-busy-summary"));
    assert!(has_text(&rt, "aoi@qq.com"));
    assert_eq!(
        element(&rt, "onboarding-sync-banner").label.as_deref(),
        Some("正在连接服务器…")
    );
    assert_eq!(
        element(&rt, "onboarding-submit").label.as_deref(),
        Some("正在连接…")
    );
    assert!(element(&rt, "onboarding-submit").disabled);
    assert!(element(&rt, "onboarding-cancel").disabled);
    assert!(!live(&rt, "onboarding-back-appearance"));
    click(&mut rt, "onboarding-cancel");
    assert_eq!(rt.state.active_route, Route::Onboarding);

    rt.state.sync_state = SyncState::Error("连接被拒绝".to_owned());
    refresh(&mut rt);
    settle(&mut rt);
    assert!(live(&rt, "onboarding-email"));
    assert!(live(&rt, "onboarding-password"));
    assert!(!element(&rt, "onboarding-cancel").disabled);
    assert!(!element(&rt, "onboarding-submit").disabled);
    assert!(element(&rt, "onboarding-sync-banner")
        .label
        .as_deref()
        .unwrap()
        .contains("连接被拒绝"));
    click(&mut rt, "onboarding-submit");
    let effects = rt.state.drain_effects();
    assert_eq!(effects.len(), 1);
    assert!(matches!(effects[0], UiEffect::LoginWithPassword(_)));
    assert_eq!(rt.state.sync_state, SyncState::Connecting);
}

#[test]
fn first_launch_waiting_oauth_cancels_in_place() {
    let mut state = connect_state(false);
    state.open_onboarding_connect();
    set_edit_text(&mut state.onboarding.email, "aoi@gmail.com");
    state.on_onboarding_email_changed();
    state.set_onboarding_oauth2(true);
    set_edit_text(&mut state.onboarding.oauth_client_id, "client-123");
    state.sync_state = SyncState::WaitingOAuth {
        auth_url: "https://accounts.example.org/auth".to_owned(),
    };
    let rt = desktop_rt(state);
    assert_eq!(
        element(&rt, "onboarding-sync-banner").label.as_deref(),
        Some("等待浏览器授权…")
    );
    assert!(!live(&rt, "onboarding-email"));
    assert!(!live(&rt, "onboarding-oauth-client-id"));
    assert!(!live(&rt, "onboarding-cancel"));
    assert!(!live(&rt, "onboarding-back-appearance"));
    let mut state = AppState::default();
    state.open_onboarding(false);
    state.open_onboarding_connect();
    set_edit_text(&mut state.onboarding.email, "aoi@gmail.com");
    state.on_onboarding_email_changed();
    state.set_onboarding_oauth2(false);
    set_edit_text(&mut state.onboarding.password, "app-password");
    state.submit_onboarding();
    state.drain_effects();
    state.sync_state = SyncState::WaitingOAuth {
        auth_url: "https://accounts.example.org/auth".to_owned(),
    };
    let mut rt = desktop_rt(state);
    settle(&mut rt);
    assert!(live(&rt, "onboarding-cancel-oauth"));
    click(&mut rt, "onboarding-cancel-oauth");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::CancelOAuth2Login]);
    assert_eq!(rt.state.sync_state, SyncState::Idle);
    assert_eq!(rt.state.active_route, Route::Onboarding);
    refresh(&mut rt);
    assert!(live(&rt, "onboarding-email"));
    assert!(live(&rt, "onboarding-password"));
}
