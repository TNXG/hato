mod support;

use hato_domain::{SyncState, ThemeMode};
use hato_ui::views::desktop::titlebar::{TITLEBAR_HEIGHT, titlebar_view};
use hato_ui::{AppState, Route, SettingsSection, UiEffect, palette, view};
use rune::{Cx, Env, Runtime, Shell};
use support::{click, demo_state, element, hover, live, rect, refresh};

fn desktop_rt(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, (1280.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn mobile_rt(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

#[test]
fn desktop_titlebar_renders_full_band_and_mobile_omits_it() {
    let rt = desktop_rt(demo_state());
    assert_eq!(TITLEBAR_HEIGHT, 40.0);
    let bar = rect(&rt, "titlebar");
    assert_eq!(bar, [0.0, 0.0, 1280.0, 40.0]);
    assert_eq!(rect(&rt, "hato-content-body")[1], 40.0);
    for key in [
        "titlebar-bar", "titlebar-leading", "titlebar-brand", "hato-brand-mark",
        "titlebar-sidebar-toggle", "titlebar-compose", "titlebar-sync", "titlebar-drag-left",
        "titlebar-search", "titlebar-drag-right", "titlebar-trailing",
        "titlebar-theme", "titlebar-settings", "titlebar-window-controls", "window-minimize",
        "window-maximize", "window-close",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert!(!live(&rt, "titlebar-layout"));
    let brand = rect(&rt, "titlebar-brand");
    let mark = rect(&rt, "hato-brand-mark");
    assert!((mark[2] - 18.0).abs() < 0.5 && (mark[3] - 18.0).abs() < 0.5, "brand mark size");
    assert!(mark[0] >= brand[0] && mark[1] >= brand[1], "brand mark inside brand top-left");
    assert!(mark[0] + mark[2] <= brand[0] + brand[2], "brand mark inside brand width");
    assert!(mark[1] + mark[3] <= brand[1] + brand[3], "brand mark inside brand height");
    assert_eq!(rect(&rt, "hato-brand-mark-left"), rect(&rt, "hato-brand-mark-right"));
    assert_eq!(element(&rt, "titlebar-compose").rect[3], 28.0);
    assert_eq!(element(&rt, "titlebar-search").rect[2], 240.0);
    assert_eq!(element(&rt, "window-minimize").rect[2], 42.0);
    assert_eq!(element(&rt, "window-maximize").rect[2], 42.0);
    assert_eq!(element(&rt, "window-close").rect[2], 44.0);
    assert!(rect(&rt, "titlebar-drag-left")[2] > 100.0);
    assert!(rect(&rt, "titlebar-drag-right")[2] > 100.0);

    let mobile = mobile_rt(demo_state());
    assert!(!live(&mobile, "titlebar"));
    assert!(!live(&mobile, "titlebar-brand"));
    assert!(!live(&mobile, "titlebar-theme"));
    assert!(!live(&mobile, "window-close"));
    assert!(live(&mobile, "mobile-inbox"));
}

#[test]
fn titlebar_navigation_compose_sync_search_and_settings_actions() {
    let mut rt = desktop_rt(demo_state());
    hover(&mut rt, "titlebar-sync");
    assert_eq!(rt.state.hovered_tooltip.as_deref(), Some("titlebar-sync"));

    click(&mut rt, "titlebar-sidebar-toggle");
    assert!(rt.state.settings.sidebar_collapsed);
    assert!(rt.state.drain_effects().contains(&UiEffect::SaveSettings));
    assert_eq!(element(&rt, "titlebar-sidebar-toggle").label.as_deref(), Some("展开侧栏"));
    click(&mut rt, "titlebar-sidebar-toggle");
    assert!(!rt.state.settings.sidebar_collapsed);

    click(&mut rt, "titlebar-compose");
    assert!(matches!(rt.state.active_route, Route::Compose(_)));
    assert!(live(&rt, "titlebar"));
    click(&mut rt, "titlebar-brand");
    assert_eq!(rt.state.active_route, Route::Mail);

    click(&mut rt, "titlebar-sync");
    assert!(rt.state.drain_effects().contains(&UiEffect::RefreshInbox));

    click(&mut rt, "titlebar-search");
    assert!(rt.state.command_palette_open);
    assert!(live(&rt, "cmdk-overlay"));
    rt.state.close_command_palette();
    refresh(&mut rt);

    click(&mut rt, "titlebar-theme");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    assert!(rt.state.drain_effects().contains(&UiEffect::SaveSettings));
    click(&mut rt, "titlebar-theme");
    assert_eq!(rt.state.settings.theme, ThemeMode::CleanLight);

    click(&mut rt, "titlebar-settings");
    assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::Accounts));
    assert!(live(&rt, "settings-accounts-pane"));
    click(&mut rt, "titlebar-settings");
    assert_eq!(rt.state.active_route, Route::Mail);
}

#[test]
fn titlebar_sync_status_label_tracks_live_sync_state() {
    let mut state = demo_state();
    state.sync_state = SyncState::Connecting;
    let mut rt = desktop_rt(state);
    assert_eq!(element(&rt, "titlebar-sync-status").label.as_deref(), Some("连接中…"));
    rt.state.sync_state = SyncState::Syncing { detail: "收件箱".to_owned() };
    refresh(&mut rt);
    assert_eq!(element(&rt, "titlebar-sync-status").label.as_deref(), Some("同步中…"));
    rt.state.sync_state = SyncState::WaitingOAuth { auth_url: "https://example.org/auth".to_owned() };
    refresh(&mut rt);
    assert_eq!(element(&rt, "titlebar-sync-status").label.as_deref(), Some("等待授权…"));
    rt.state.sync_state = SyncState::Error("连接失败".to_owned());
    refresh(&mut rt);
    assert_eq!(element(&rt, "titlebar-sync-status").label.as_deref(), Some("同步失败"));
    rt.state.sync_state = SyncState::Idle;
    refresh(&mut rt);
    assert!(!live(&rt, "titlebar-sync-status"));
}

#[test]
fn titlebar_onboarding_shows_brand_progress_theme_and_window_controls() {
    let mut state = AppState::default();
    state.open_onboarding(false);
    let mut rt = desktop_rt(state);
    for key in [
        "titlebar", "titlebar-brand", "hato-brand-mark", "titlebar-theme", "window-minimize",
        "window-maximize", "window-close", "titlebar-onboarding-progress",
        "titlebar-step-welcome", "titlebar-step-appearance", "titlebar-step-connect",
        "titlebar-step-line-1", "titlebar-step-line-2", "titlebar-drag-left",
        "titlebar-drag-right",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    for key in [
        "titlebar-sidebar-toggle", "titlebar-compose", "titlebar-sync", "titlebar-search",
        "titlebar-layout", "titlebar-settings",
    ] {
        assert!(!live(&rt, key), "{key} must be hidden on onboarding");
    }
    assert_eq!(
        element(&rt, "titlebar-onboarding-progress").label.as_deref(),
        Some("引导步骤：第 1 步，共 3 步")
    );
    assert_eq!(element(&rt, "titlebar-step-welcome").label.as_deref(), Some("欢迎"));
    assert_eq!(element(&rt, "titlebar-step-appearance").label.as_deref(), Some("外观"));
    assert_eq!(element(&rt, "titlebar-step-connect").label.as_deref(), Some("邮箱"));
    let progress = rect(&rt, "titlebar-onboarding-progress");
    assert!((progress[0] + progress[2] / 2.0 - 640.0).abs() < 1.5, "progress must be centered");
    assert!(progress[1] >= 0.0 && progress[1] + progress[3] <= TITLEBAR_HEIGHT);
    assert!(rect(&rt, "titlebar-drag-left")[2] > 100.0);
    assert!(rect(&rt, "titlebar-drag-right")[2] > 100.0);

    click(&mut rt, "titlebar-theme");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    click(&mut rt, "titlebar-brand");
    assert_eq!(rt.state.active_route, Route::Onboarding);
    click(&mut rt, "window-minimize");
    assert!(live(&rt, "window-maximize"));
    click(&mut rt, "window-close");
    assert_eq!(rt.take_shell_request(), Some(Shell::Close));

    let mut state = demo_state();
    state.open_onboarding(true);
    let mut rt = desktop_rt(state);
    click(&mut rt, "titlebar-brand");
    assert_eq!(rt.state.active_route, Route::Mail);
}

#[test]
fn titlebar_progress_advances_with_onboarding_step_at_narrow_desktop() {
    let mut state = AppState::default();
    state.open_onboarding(false);
    state.start_onboarding_setup();
    let mut rt = Runtime::new(state, view, (960.0, 640.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert_eq!(
        element(&rt, "titlebar-onboarding-progress").label.as_deref(),
        Some("引导步骤：第 2 步，共 3 步")
    );
    let progress = rect(&rt, "titlebar-onboarding-progress");
    assert!((progress[0] + progress[2] / 2.0 - 480.0).abs() < 1.5);
    assert_eq!(rect(&rt, "titlebar")[2], 960.0);
    assert!(live(&rt, "titlebar-step-welcome"));
    assert!(live(&rt, "titlebar-step-connect"));
    assert!(live(&rt, "window-minimize"));
    assert!(live(&rt, "window-close"));

    rt.state.open_onboarding_connect();
    refresh(&mut rt);
    assert_eq!(
        element(&rt, "titlebar-onboarding-progress").label.as_deref(),
        Some("引导步骤：第 3 步，共 3 步")
    );
    assert!(live(&rt, "titlebar-step-connect"));
    assert!(live(&rt, "window-close"));
}

#[test]
fn titlebar_window_control_clicks_request_minimize_maximize_restore_and_close() {
    let mut rt = desktop_rt(demo_state());
    click(&mut rt, "window-minimize");
    assert_eq!(element(&rt, "window-minimize").label.as_deref(), Some("最小化"));
    assert!(live(&rt, "window-maximize"));

    click(&mut rt, "window-maximize");
    assert!(rt.take_toggle_maximized(), "maximize click must ask the window to maximize");
    assert!(!rt.take_toggle_maximized());

    let mut maximized_rt = Runtime::new(
        demo_state(),
        |s: &AppState, _: &mut Cx<AppState>| {
            titlebar_view(s, &palette(s.settings.theme), true)
        },
        (600.0, 80.0),
        Env::new(false, 1.0),
    );
    maximized_rt.frame(0.0);
    assert_eq!(element(&maximized_rt, "window-maximize").label.as_deref(), Some("还原"));
    click(&mut maximized_rt, "window-maximize");
    assert!(maximized_rt.take_toggle_maximized());
    click(&mut maximized_rt, "window-close");
    assert_eq!(maximized_rt.take_shell_request(), Some(Shell::Close));
    assert_eq!(element(&maximized_rt, "window-close").label.as_deref(), Some("关闭"));
}
