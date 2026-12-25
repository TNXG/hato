#![allow(dead_code)]
#![forbid(unsafe_code)]

#[path = "../src/controller.rs"]
mod controller;
#[path = "../src/controller_effects.rs"]
mod controller_effects;
#[path = "../src/sync_auth.rs"]
mod sync_auth;
#[path = "../src/sync_worker.rs"]
mod sync_worker;
mod common;

use common::{message, remote_account};
use controller::HatoController;
use hato_domain::{FolderId, MessageId, SyncState};
use hato_proto::{DeltaBatch, SyncCursor};
use hato_ui::model::onboarding::set_edit_text;
use hato_ui::{AppState, OnboardingStep, Route, UiEffect, view};
use rune::{Env, Runtime};
use sync_worker::SyncEvent;

fn connect_state(can_cancel: bool) -> (HatoController, AppState) {
    let controller = HatoController::open_in_memory().expect("open store");
    let mut state = controller.hydrate().expect("hydrate");
    if can_cancel {
        state.open_onboarding(true);
    } else {
        state.open_onboarding(false);
        state.start_onboarding_setup();
        state.open_onboarding_connect();
    }
    set_edit_text(&mut state.onboarding.email, "lin.zhixia@fastmail.com");
    state.on_onboarding_email_changed();
    set_edit_text(&mut state.onboarding.password, "app-password");
    (controller, state)
}

fn desktop_rt(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, (960.0, 640.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn live(rt: &Runtime<AppState>, key: &str) -> bool {
    rt.elements().into_iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
}

fn element(rt: &Runtime<AppState>, key: &str) -> rune::runtime::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("rendered element not found: {key}"))
}

fn click(rt: &mut Runtime<AppState>, key: &str) {
    rt.frame(0.0);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("clickable key not found: {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

fn login_account() -> hato_domain::Account {
    remote_account("acc-lin-zhixia-fastmail-com", "lin.zhixia@fastmail.com")
}

#[test]
fn connected_panel_shows_real_sync_status_and_enters_mail() {
    let account = login_account();
    let inbox = FolderId::from("acc-lin-zhixia-fastmail-com-inbox");
    let (mut controller, mut state) = connect_state(false);
    controller
        .apply_sync_event(&mut state, SyncEvent::LoginSucceeded { account: account.clone() })
        .expect("login succeeded");
    assert!(state.onboarding.connected);
    assert_eq!(state.active_route, Route::Onboarding);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert_eq!(state.onboarding.email.text, "lin.zhixia@fastmail.com");
    assert!(state.onboarding.password.text.is_empty());

    let mut rt = desktop_rt(state);
    assert!(live(&rt, "onboarding-connected"));
    for key in ["onboarding-email", "onboarding-password", "onboarding-submit"] {
        assert!(!live(&rt, key), "form key still visible: {key}");
    }
    assert_eq!(
        element(&rt, "onboarding-connected-status").label.as_deref(),
        Some("正在同步邮件…")
    );
    assert!(!element(&rt, "onboarding-enter-mail").disabled);

    let batch = DeltaBatch::new(
        vec![message(&account.id, &inbox, "m-login", "登录后同步")],
        vec![],
        SyncCursor::new(1, 12, 12),
    );
    controller
        .apply_sync_event(
            &mut rt.state,
            SyncEvent::SyncCompleted {
                account_id: account.id.clone(),
                folder_name: "INBOX".into(),
                folder_id: inbox.clone(),
                folders: vec![],
                batch,
            },
        )
        .expect("sync completed");
    assert_eq!(rt.state.sync_state, SyncState::Idle);
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Connect);
    assert!(!rt.state.onboarding.can_cancel);
    assert!(rt.state.messages.iter().any(|m| m.id == MessageId::from("m-login")));
    rt.invalidate();
    rt.frame(0.016);
    assert_eq!(
        element(&rt, "onboarding-connected-status").label.as_deref(),
        Some("已连接")
    );
    click(&mut rt, "onboarding-enter-mail");
    assert_eq!(rt.state.active_route, Route::Mail);
}

#[test]
fn connected_panel_after_sync_failure_still_enters_mail() {
    let account = login_account();
    let (mut controller, mut state) = connect_state(false);
    controller
        .apply_sync_event(&mut state, SyncEvent::LoginSucceeded { account: account.clone() })
        .expect("login succeeded");
    controller
        .apply_sync_event(
            &mut state,
            SyncEvent::SyncFailed {
                account_id: account.id,
                message: "imap down".into(),
            },
        )
        .expect("sync failed");
    assert_eq!(state.sync_state, SyncState::Error("imap down".into()));
    assert!(state.onboarding.connected);

    let mut rt = desktop_rt(state);
    assert!(live(&rt, "onboarding-connected"));
    assert_eq!(
        element(&rt, "onboarding-connected-status").label.as_deref(),
        Some("同步遇到问题")
    );
    assert!(!element(&rt, "onboarding-enter-mail").disabled);
    click(&mut rt, "onboarding-enter-mail");
    assert_eq!(rt.state.active_route, Route::Mail);
}

#[test]
fn login_succeeded_outside_connect_keeps_legacy_mail_flow() {
    for step in 0..3 {
        let mut controller = HatoController::open_in_memory().expect("open store");
        let mut state = controller.hydrate().expect("hydrate");
        match step {
            0 => {}
            1 => state.start_onboarding_setup(),
            _ => {
                state.open_onboarding(true);
                state.cancel_onboarding();
                assert_eq!(state.active_route, Route::Mail);
            }
        }
        let account = remote_account("acc-legacy", "legacy@example.com");
        controller
            .apply_sync_event(&mut state, SyncEvent::LoginSucceeded { account })
            .expect("legacy login");
        assert_eq!(state.active_route, Route::Mail, "step {step}");
        assert!(!state.onboarding.connected, "step {step}");
        assert!(!state.onboarding.can_cancel, "step {step}");
        assert!(matches!(state.sync_state, SyncState::Syncing { .. }), "step {step}");
    }
}

#[test]
fn last_account_removal_after_connected_login_returns_to_first_launch() {
    let account = login_account();
    let (mut controller, mut state) = connect_state(false);
    controller
        .apply_sync_event(&mut state, SyncEvent::LoginSucceeded { account: account.clone() })
        .expect("login succeeded");
    assert!(state.onboarding.connected);
    state.open_mail();
    assert_eq!(state.active_route, Route::Mail);

    state.queue_effect(UiEffect::RemoveAccount(account.id.clone()));
    controller.drain_effects(&mut state).expect("remove last account");
    assert!(controller.store().list_accounts().unwrap().is_empty());
    assert_eq!(state.active_route, Route::Onboarding);
    assert_eq!(state.onboarding.step, OnboardingStep::Welcome);
    assert!(!state.onboarding.connected);
    assert!(!state.onboarding.can_cancel);
    assert!(state.onboarding.email.text.is_empty());
    assert!(state.onboarding.password.text.is_empty());
    assert_eq!(state.sync_state, SyncState::Idle);
    assert!(state.selected_folder.is_none());
    assert!(state.selected_message.is_none());
}

#[test]
fn login_failure_and_oauth_events_surface_on_connect_form() {
    let (mut controller, mut state) = connect_state(true);
    controller.worker.queue_event(SyncEvent::LoginFailed("密码或授权码无效".into()));
    assert!(controller.poll_background(&mut state).expect("poll failure"));
    assert_eq!(state.sync_state, SyncState::Error("密码或授权码无效".into()));
    assert_eq!(state.status_notice.as_deref(), Some("密码或授权码无效"));
    assert_eq!(state.active_route, Route::Onboarding);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert!(state.onboarding.can_cancel);

    let mut rt = desktop_rt(state);
    assert!(live(&rt, "onboarding-sync-banner"));
    let label = element(&rt, "onboarding-sync-banner").label.unwrap_or_default();
    assert!(label.contains("登录失败"), "banner label {label}");
    assert_eq!(
        element(&rt, "onboarding-submit").label.as_deref(),
        Some("连接")
    );
    click(&mut rt, "onboarding-cancel");
    assert_eq!(rt.state.active_route, Route::Mail);
    assert_eq!(rt.state.sync_state, SyncState::Idle);

    let (mut controller, mut state) = connect_state(true);
    controller.worker.queue_event(SyncEvent::OAuthUrlReady(
        "https://auth.example.test/authorize".into(),
    ));
    assert!(controller.poll_background(&mut state).expect("poll oauth"));
    assert_eq!(
        state.sync_state,
        SyncState::WaitingOAuth { auth_url: "https://auth.example.test/authorize".into() }
    );
    let mut rt = desktop_rt(state);
    assert_eq!(
        element(&rt, "onboarding-sync-banner").label.as_deref(),
        Some("等待浏览器授权…")
    );
    click(&mut rt, "onboarding-cancel-oauth");
    assert_eq!(rt.state.sync_state, SyncState::Idle);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::CancelOAuth2Login]);
    controller.drain_effects(&mut rt.state).expect("cancel oauth effect");
    assert_eq!(rt.state.sync_state, SyncState::Idle);
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Connect);
}
