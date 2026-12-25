mod support;

use hato_domain::{Density, SyncState, ThemeMode};
use hato_ui::model::onboarding::OnboardingStep;
use hato_ui::{AppState, Route, UiEffect, view};
use rune::{Env, Runtime};
use support::{click, demo_state, element, live, rect, refresh};

fn onboarding_state(can_cancel: bool) -> AppState {
    let mut state = AppState::default();
    state.open_onboarding(can_cancel);
    state
}

fn desktop_rt(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, (960.0, 640.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn wide_rt(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, (1280.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn mobile_rt(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn inside_width(rt: &Runtime<AppState>, keys: &[&str], width: f32) {
    for key in keys {
        let r = rect(rt, key);
        assert!(r[0] >= -0.5, "{key} starts left of viewport: {r:?}");
        assert!(r[0] + r[2] <= width + 0.5, "{key} overflows viewport: {r:?}");
        assert!(r[2] > 0.0 && r[3] > 0.0, "{key} collapsed: {r:?}");
    }
}

#[test]
fn welcome_flows_through_appearance_to_connect_and_back() {
    let state = onboarding_state(false);
    assert_eq!(state.onboarding.step, OnboardingStep::Welcome);
    assert!(state.onboarding.step_forward);
    let mut rt = desktop_rt(state);
    for key in [
        "onboarding-root", "onboarding-step-welcome", "onboarding-welcome-hero",
        "onboarding-welcome-brand", "onboarding-welcome-headline", "onboarding-welcome-copy",
        "onboarding-start", "onboarding-welcome-preview", "onboarding-welcome-window",
        "onboarding-welcome-window-side", "onboarding-welcome-window-list",
        "onboarding-welcome-window-reader", "onboarding-welcome-mail-0",
        "onboarding-welcome-mail-3", "onboarding-welcome-folder-4",
        "titlebar-onboarding-progress", "titlebar-step-welcome", "titlebar-step-appearance",
        "titlebar-step-connect",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    for key in [
        "onboarding-rail", "onboarding-surface", "onboarding-step-appearance",
        "onboarding-step-connect", "onboarding-mobile-header",
    ] {
        assert!(!live(&rt, key), "{key} must not be on the welcome step");
    }

    // Half-inbox split matches the reference: 380pt copy column, mock window inset 36pt.
    let hero = rect(&rt, "onboarding-welcome-hero");
    assert_eq!(hero[2], 380.0);
    let preview = rect(&rt, "onboarding-welcome-preview");
    assert_eq!(preview[0], 380.0);
    assert_eq!(preview[2], 580.0);
    let window = rect(&rt, "onboarding-welcome-window");
    assert_eq!(window[0], 416.0);
    assert_eq!(window[1], 76.0);
    assert_eq!(window[2], 544.0);
    assert_eq!(window[3], 564.0);
    assert_eq!(rect(&rt, "onboarding-start")[3], 40.0);

    let progress = rect(&rt, "titlebar-onboarding-progress");
    let center = progress[0] + progress[2] / 2.0;
    assert!((center - 480.0).abs() < 1.5, "progress center {center}");
    assert_eq!(
        element(&rt, "titlebar-onboarding-progress").label.as_deref(),
        Some("引导步骤：第 1 步，共 3 步")
    );

    // Wider window keeps the same fixed copy column while the inbox grows.
    let wide = wide_rt(onboarding_state(false));
    assert_eq!(rect(&wide, "onboarding-welcome-hero")[2], 380.0);
    let wide_window = rect(&wide, "onboarding-welcome-window");
    assert_eq!(wide_window[0], 416.0);
    assert_eq!(wide_window[1], 76.0);
    assert_eq!(wide_window[2], 864.0);
    assert_eq!(wide_window[3], 724.0);
    let wide_progress = rect(&wide, "titlebar-onboarding-progress");
    assert!((wide_progress[0] + wide_progress[2] / 2.0 - 640.0).abs() < 1.5);

    click(&mut rt, "onboarding-start");
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Appearance);
    assert!(rt.state.onboarding.step_forward);
    refresh(&mut rt);
    for key in [
        "onboarding-step-appearance", "onboarding-appearance-header",
        "onboarding-appearance-container", "appearance-preview", "appearance-controls",
        "theme-clean-light", "theme-graphite-seal", "theme-washi-light", "theme-sumi-dark",
        "density-spacious", "density-compact", "onboarding-back-welcome",
        "onboarding-connect-next",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert!(!live(&rt, "onboarding-step-welcome"));
    assert_eq!(rect(&rt, "appearance-preview")[3], 320.0);
    assert_eq!(element(&rt, "titlebar-onboarding-progress").label.as_deref(), Some("引导步骤：第 2 步，共 3 步"));
    let container = rect(&rt, "onboarding-appearance-container");
    assert_eq!(container[2], 740.0);
    assert!((container[0] - 110.0).abs() < 1.0, "container x {container:?}");

    // Shared controls update live preview and queue exactly one save per real change.
    rt.state.drain_effects();
    click(&mut rt, "theme-sumi-dark");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    refresh(&mut rt);
    assert!(live(&rt, "appearance-preview"));
    click(&mut rt, "theme-sumi-dark");
    assert!(rt.state.drain_effects().is_empty(), "re-selecting must not save again");

    click(&mut rt, "theme-washi-light");
    assert_eq!(rt.state.settings.theme, ThemeMode::WashiLight);
    assert_eq!(rt.state.last_light_theme, ThemeMode::WashiLight);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);

    click(&mut rt, "density-compact");
    assert_eq!(rt.state.settings.density, Density::Compact);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    refresh(&mut rt);
    assert!(!live(&rt, "appearance-preview-snippet-0"));
    click(&mut rt, "density-compact");
    assert!(rt.state.drain_effects().is_empty());
    click(&mut rt, "density-spacious");
    assert_eq!(rt.state.settings.density, Density::Spacious);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    refresh(&mut rt);
    assert!(live(&rt, "appearance-preview-snippet-0"));

    click(&mut rt, "onboarding-connect-next");
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Connect);
    assert!(rt.state.onboarding.step_forward);
    refresh(&mut rt);
    for key in [
        "onboarding-email", "onboarding-submit", "onboarding-back-appearance",
        "titlebar-onboarding-progress",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert!(!live(&rt, "onboarding-step-welcome"));
    assert!(!live(&rt, "onboarding-step-appearance"));
    assert_eq!(element(&rt, "titlebar-onboarding-progress").label.as_deref(), Some("引导步骤：第 3 步，共 3 步"));

    click(&mut rt, "onboarding-back-appearance");
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Appearance);
    assert!(!rt.state.onboarding.step_forward);
    refresh(&mut rt);
    assert!(live(&rt, "onboarding-step-appearance"));
    assert!(live(&rt, "onboarding-back-welcome"));
    click(&mut rt, "onboarding-back-welcome");
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Welcome);
    assert!(!rt.state.onboarding.step_forward);
    refresh(&mut rt);
    assert!(live(&rt, "onboarding-step-welcome"));
    assert!(!live(&rt, "onboarding-step-appearance"));
}

#[test]
fn first_launch_has_no_cancel_and_settings_opens_connect_with_cancel() {
    let mut rt = desktop_rt(onboarding_state(false));
    assert!(!live(&rt, "onboarding-cancel"));
    click(&mut rt, "onboarding-start");
    refresh(&mut rt);
    assert!(!live(&rt, "onboarding-cancel"));
    click(&mut rt, "onboarding-connect-next");
    refresh(&mut rt);
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Connect);
    assert!(live(&rt, "onboarding-email"));
    assert!(live(&rt, "onboarding-back-appearance"));
    assert!(!live(&rt, "onboarding-cancel"));
    rt.state.cancel_onboarding();
    assert_eq!(rt.state.active_route, Route::Onboarding);

    // Settings "add account" lands directly on Connect and can cancel back to Mail.
    let mut state = demo_state();
    state.open_onboarding(true);
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    assert!(state.onboarding.can_cancel);
    let mut rt = desktop_rt(state);
    for key in ["onboarding-email", "onboarding-cancel"] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert!(
        !live(&rt, "onboarding-back-appearance"),
        "settings launch must not show the first-launch previous step"
    );
    click(&mut rt, "onboarding-cancel");
    assert_eq!(rt.state.active_route, Route::Mail);

    let mut state = demo_state();
    state.open_onboarding(true);
    let mut mobile = mobile_rt(state);
    assert!(live(&mobile, "onboarding-mobile-cancel"));
    assert!(!live(&mobile, "onboarding-cancel"), "mobile must keep only the header cancel");
    assert_eq!(element(&mobile, "onboarding-mobile-step").label.as_deref(), Some("3 / 3"));
    click(&mut mobile, "onboarding-mobile-cancel");
    assert_eq!(mobile.state.active_route, Route::Mail);
}

#[test]
fn mobile_header_cancel_is_44pt_and_disabled_only_while_connecting() {
    let mut state = demo_state();
    state.open_onboarding(true);
    state.sync_state = SyncState::Connecting;
    let mut rt = mobile_rt(state);
    let cancel = element(&rt, "onboarding-mobile-cancel");
    assert_eq!(cancel.rect[3], 44.0);
    assert!(cancel.disabled);
    click(&mut rt, "onboarding-mobile-cancel");
    assert_eq!(rt.state.active_route, Route::Onboarding);

    rt.state.sync_state = SyncState::WaitingOAuth {
        auth_url: "https://accounts.example.org/auth".to_owned(),
    };
    refresh(&mut rt);
    let cancel = element(&rt, "onboarding-mobile-cancel");
    assert_eq!(cancel.rect[3], 44.0);
    assert!(!cancel.disabled);
    assert!(!live(&rt, "onboarding-cancel"), "mobile must keep only the header cancel");
    click(&mut rt, "onboarding-mobile-cancel");
    assert_eq!(rt.state.active_route, Route::Mail);
    assert!(rt.state.drain_effects().contains(&UiEffect::CancelOAuth2Login));
}

#[test]
fn mobile_welcome_appearance_and_navigation_stay_within_viewport() {
    let rt = mobile_rt(onboarding_state(false));
    for key in [
        "onboarding-root", "onboarding-mobile-header", "onboarding-mobile-step",
        "onboarding-mobile-progress", "onboarding-step-welcome", "onboarding-welcome-hero",
        "onboarding-welcome-brand", "onboarding-welcome-headline", "onboarding-welcome-copy",
        "onboarding-start", "onboarding-welcome-window", "onboarding-welcome-window-list",
        "onboarding-welcome-window-reader", "onboarding-welcome-mail-0", "onboarding-mobile-body",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    for key in ["onboarding-mobile-cancel", "onboarding-surface", "onboarding-rail", "titlebar",
        "onboarding-welcome-window-side"] {
        assert!(!live(&rt, key), "{key} must be hidden on mobile first launch");
    }
    assert_eq!(element(&rt, "onboarding-mobile-step").label.as_deref(), Some("1 / 3"));
    assert!(rect(&rt, "onboarding-step-welcome")[1] >= rect(&rt, "onboarding-mobile-header")[1]);
    let size = element(&rt, "onboarding-welcome-headline").text_size.expect("laid-out headline");
    assert!(size[1] <= 72.0, "headline must stay within two reading lines: {size:?}");
    inside_width(&rt, &["onboarding-welcome-headline", "onboarding-welcome-copy",
        "onboarding-start", "onboarding-welcome-window"], 390.0);
    assert_eq!(rect(&rt, "onboarding-start")[3], 44.0);
    assert!(element(&rt, "onboarding-mobile-body").scroll_axes[1], "mobile body must scroll");

    let mut rt = rt;
    click(&mut rt, "onboarding-start");
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Appearance);
    refresh(&mut rt);
    for key in [
        "onboarding-step-appearance", "onboarding-appearance-header", "appearance-preview",
        "appearance-controls", "theme-clean-light", "theme-sumi-dark", "density-compact",
        "onboarding-back-welcome", "onboarding-connect-next",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert!(live(&rt, "onboarding-mobile-body"));
    assert_eq!(element(&rt, "onboarding-mobile-step").label.as_deref(), Some("2 / 3"));
    assert_eq!(rect(&rt, "appearance-preview")[3], 215.0);
    for key in ["theme-clean-light", "theme-graphite-seal", "theme-washi-light", "theme-sumi-dark",
        "density-spacious", "density-compact"] { assert!(rect(&rt, key)[3] >= 44.0, "{key} touch target"); }
    inside_width(&rt, &["onboarding-appearance-header", "appearance-preview", "theme-clean-light",
        "density-compact", "onboarding-back-welcome", "onboarding-connect-next"], 390.0);

    click(&mut rt, "onboarding-connect-next");
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Connect);
    refresh(&mut rt);
    assert!(live(&rt, "onboarding-email"));
    assert!(live(&rt, "onboarding-back-appearance"));
    assert_eq!(element(&rt, "onboarding-mobile-step").label.as_deref(), Some("3 / 3"));
    click(&mut rt, "onboarding-back-appearance");
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Appearance);
    refresh(&mut rt);
    assert!(live(&rt, "onboarding-step-appearance"));
    click(&mut rt, "onboarding-back-welcome");
    assert_eq!(rt.state.onboarding.step, OnboardingStep::Welcome);
    refresh(&mut rt);
    assert!(live(&rt, "onboarding-step-welcome"));
}
