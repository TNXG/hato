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

use std::path::PathBuf;

use common::{add_account, remote_account, temp_dir};
use controller::HatoController;
use hato_domain::{Density, DesktopLayout, ThemeMode};
use hato_ui::model::onboarding::set_edit_text;
use hato_ui::{AppState, OnboardingStep, Route, SettingsSection, UiEffect, view};
use rune::{Env, Runtime};
use sync_worker::SyncEvent;

fn temp_db(label: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(label);
    let db = dir.join("hato.db");
    (dir, db)
}

fn click(rt: &mut Runtime<AppState>, key: &str) {
    rt.frame(0.0);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("clickable key not found: {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

#[test]
fn appearance_controls_persist_across_reopen() {
    let (dir, db) = temp_db("appearance-prefs");
    let mut controller = HatoController::open(&db).expect("open file store");
    add_account(&controller, "acc-pref");
    let mut state = controller.hydrate().expect("hydrate");
    state.open_settings(SettingsSection::Appearance);
    assert_eq!(state.active_route, Route::Settings(SettingsSection::Appearance));
    assert_eq!(state.settings.theme, ThemeMode::CleanLight);
    assert_eq!(state.settings.density, Density::Spacious);

    let mut rt = Runtime::new(state, view, (1280.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "theme-graphite-seal");
    assert_eq!(rt.state.settings.theme, ThemeMode::GraphiteSeal);
    assert_eq!(rt.state.pending_effects, vec![UiEffect::SaveSettings]);
    assert_eq!(controller.drain_effects(&mut rt.state).expect("save theme"), 1);

    click(&mut rt, "density-compact");
    assert_eq!(rt.state.settings.density, Density::Compact);
    assert_eq!(rt.state.pending_effects, vec![UiEffect::SaveSettings]);
    assert_eq!(controller.drain_effects(&mut rt.state).expect("save density"), 1);

    click(&mut rt, "layout-horizontal-table");
    assert_eq!(rt.state.settings.layout, DesktopLayout::HorizontalTable);
    assert_eq!(controller.drain_effects(&mut rt.state).expect("save layout"), 1);

    click(&mut rt, "density-compact");
    assert!(rt.state.pending_effects.is_empty(), "unchanged density must not save");
    click(&mut rt, "theme-graphite-seal");
    assert!(rt.state.pending_effects.is_empty(), "unchanged theme must not save");
    assert_eq!(rt.state.settings.theme, ThemeMode::GraphiteSeal);
    assert_eq!(rt.state.settings.density, Density::Compact);
    drop(rt);
    drop(controller);

    let reopened = HatoController::open(&db).expect("reopen file store");
    let rehydrated = reopened.hydrate().expect("rehydrate");
    assert_eq!(rehydrated.settings.theme, ThemeMode::GraphiteSeal);
    assert_eq!(rehydrated.settings.density, Density::Compact);
    assert_eq!(rehydrated.settings.layout, DesktopLayout::HorizontalTable);
    assert_eq!(rehydrated.last_light_theme, ThemeMode::GraphiteSeal);
    drop(reopened);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn refresh_preserves_unsaved_appearance_until_effects_drain() {
    let (dir, db) = temp_db("appearance-refresh");
    let mut controller = HatoController::open(&db).expect("open file store");
    add_account(&controller, "acc-refresh");
    let mut state = controller.hydrate().expect("hydrate");

    state.set_theme(ThemeMode::WashiLight);
    state.settings.density = Density::Compact;
    state.queue_effect(UiEffect::SaveSettings);
    assert_eq!(controller.store().load_settings().unwrap().theme, ThemeMode::CleanLight);

    controller.refresh(&mut state).expect("refresh mail data");
    assert_eq!(state.settings.theme, ThemeMode::WashiLight);
    assert_eq!(state.settings.density, Density::Compact);
    assert_eq!(state.pending_effects, vec![UiEffect::SaveSettings]);
    assert_eq!(controller.store().load_settings().unwrap().theme, ThemeMode::CleanLight);

    let count = controller.drain_effects(&mut state).expect("drain effects");
    assert_eq!(count, 1);
    assert_eq!(state.settings.theme, ThemeMode::WashiLight);
    assert_eq!(state.settings.density, Density::Compact);
    assert_eq!(controller.store().load_settings().unwrap().theme, ThemeMode::WashiLight);
    assert_eq!(controller.store().load_settings().unwrap().density, Density::Compact);
    drop(controller);

    let reopened = HatoController::open(&db).expect("reopen file store");
    let rehydrated = reopened.hydrate().expect("rehydrate");
    assert_eq!(rehydrated.settings.theme, ThemeMode::WashiLight);
    assert_eq!(rehydrated.settings.density, Density::Compact);
    drop(reopened);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn login_succeeded_refresh_keeps_pending_appearance_and_reopens() {
    let (dir, db) = temp_db("appearance-login");
    let mut controller = HatoController::open(&db).expect("open file store");
    let mut state = controller.hydrate().expect("hydrate");
    state.set_theme(ThemeMode::WashiLight);
    state.settings.density = Density::Compact;
    state.queue_effect(UiEffect::SaveSettings);
    state.start_onboarding_setup();
    state.open_onboarding_connect();
    assert_eq!(state.onboarding.step, OnboardingStep::Connect);
    set_edit_text(&mut state.onboarding.email, "lin.zhixia@fastmail.com");
    state.on_onboarding_email_changed();

    let account = remote_account("acc-lin-zhixia-fastmail-com", "lin.zhixia@fastmail.com");
    controller.worker.queue_event(SyncEvent::LoginSucceeded { account });
    assert!(controller.poll_background(&mut state).expect("poll login"));
    assert!(state.onboarding.connected);
    assert_eq!(state.active_route, Route::Onboarding);
    assert_eq!(state.settings.theme, ThemeMode::WashiLight);
    assert_eq!(state.settings.density, Density::Compact);

    controller.drain_effects(&mut state).expect("drain effects");
    assert_eq!(state.settings.theme, ThemeMode::WashiLight);
    assert_eq!(state.settings.density, Density::Compact);
    drop(controller);

    let reopened = HatoController::open(&db).expect("reopen file store");
    let rehydrated = reopened.hydrate().expect("rehydrate");
    assert_eq!(rehydrated.settings.theme, ThemeMode::WashiLight);
    assert_eq!(rehydrated.settings.density, Density::Compact);
    assert_eq!(rehydrated.accounts.len(), 1);
    drop(reopened);
    std::fs::remove_dir_all(&dir).ok();
}
