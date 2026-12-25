use hato_domain::SyncState;
use hato_ui::model::onboarding::set_edit_text;
use hato_ui::{AppState, Route, UiEffect, view};
use rune::{Env, Runtime};

use crate::helpers::{connect_state, mobile_rt, settle};
use crate::support::{click, element, rect};

fn desktop_960(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, (960.0, 640.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn custom_connect_state(advanced: bool) -> AppState {
    let mut state = connect_state(true);
    state.open_onboarding_connect();
    set_edit_text(&mut state.onboarding.email, "demo@example.org");
    state.on_onboarding_email_changed();
    set_edit_text(&mut state.onboarding.password, "secret-9");
    set_edit_text(&mut state.onboarding.imap_host, "imap.example.org");
    set_edit_text(&mut state.onboarding.smtp_host, "smtp.example.org");
    if advanced {
        state.onboarding.show_advanced = true;
        set_edit_text(&mut state.onboarding.display_name, "Demo");
    }
    state
}

#[test]
fn desktop_connect_heading_starts_at_design_offset_in_idle_and_busy() {
    let mut idle = desktop_960(custom_connect_state(false));
    let heading = rect(&idle, "onboarding-connect-heading");
    assert!(
        (104.0..=110.0).contains(&heading[1]),
        "desktop heading y should sit near 108: {heading:?}"
    );
    assert!(element(&idle, "onboarding-step-connect").scroll_axes[1]);
    idle.pointer_move(480.0, 400.0);
    idle.wheel(480.0, 400.0, -400.0);
    settle(&mut idle);
    let cta = rect(&idle, "onboarding-submit");
    assert!(
        cta[1] >= 0.0 && cta[1] + cta[3] <= 640.0,
        "desktop custom CTA not reachable by scroll: {cta:?}"
    );

    let mut busy_state = custom_connect_state(false);
    busy_state.sync_state = SyncState::Connecting;
    let busy = desktop_960(busy_state);
    let busy_heading = rect(&busy, "onboarding-connect-heading");
    assert_eq!(busy_heading[1], heading[1]);
    assert!(element(&busy, "onboarding-submit").disabled);
}

#[test]
fn mobile_inputs_are_touch_sized_and_tall_form_scrolls_to_cta() {
    let mut rt = mobile_rt(custom_connect_state(true));
    for key in [
        "onboarding-email",
        "onboarding-password",
        "onboarding-imap-host",
        "onboarding-imap-port",
        "onboarding-smtp-host",
        "onboarding-smtp-port",
        "onboarding-display-name",
        "onboarding-imap-tls",
        "onboarding-smtp-tls",
        "onboarding-advanced-toggle",
    ] {
        assert!(
            rect(&rt, key)[3] >= 44.0,
            "touch target under 44pt: {key} {:?}",
            rect(&rt, key)
        );
    }
    let step = element(&rt, "onboarding-step-connect");
    assert!(step.scroll_axes[1], "tall mobile connect form must scroll");
    let before = rect(&rt, "onboarding-submit");
    assert!(before[1] + before[3] > 844.0, "CTA should start below fold: {before:?}");
    rt.pointer_move(195.0, 500.0);
    for _ in 0..8 {
        rt.wheel(195.0, 500.0, -400.0);
        rt.frame(0.016);
    }
    settle(&mut rt);
    let cta = rect(&rt, "onboarding-submit");
    assert!(
        cta[1] >= 0.0 && cta[1] + cta[3] <= 844.0,
        "CTA not reachable by scroll: {cta:?}"
    );
    click(&mut rt, "onboarding-submit");
    let effects = rt.state.drain_effects();
    assert_eq!(effects.len(), 1);
    assert!(matches!(effects[0], UiEffect::LoginWithPassword(_)));
    assert_eq!(rt.state.active_route, Route::Onboarding);
    assert_eq!(rt.state.sync_state, SyncState::Connecting);
}
