#![allow(dead_code)]
#![forbid(unsafe_code)]

#[path = "../src/controller.rs"]
mod controller;
#[path = "../src/controller_effects.rs"]
mod controller_effects;
#[path = "../src/scenes.rs"]
mod scenes;
#[path = "../src/sync_auth.rs"]
mod sync_auth;
#[path = "../src/sync_worker.rs"]
mod sync_worker;

use hato_domain::{Density, SyncState, ThemeMode};
use hato_ui::{AppState, OnboardingStep, Route, SettingsSection};

fn apply(name: &str) -> AppState {
    let mut state = AppState::default();
    let mutate = scenes::SCENES
        .iter()
        .find(|(scene, _)| *scene == name)
        .map(|(_, mutate)| *mutate)
        .unwrap_or_else(|| panic!("missing scene {name}"));
    mutate(&mut state);
    state
}

#[test]
fn scene_list_contains_all_contract_names() {
    let names: Vec<&str> = scenes::SCENES.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        vec![
            "onboarding",
            "onboarding-dark",
            "onboarding-mobile",
            "onboarding-style",
            "onboarding-connect",
            "empty-inbox",
            "appearance",
            "compact-inbox",
            "spacious-inbox",
        ]
    );
}

#[test]
fn onboarding_scenes_boot_into_empty_onboarding() {
    for name in [
        "onboarding",
        "onboarding-dark",
        "onboarding-mobile",
        "onboarding-style",
        "onboarding-connect",
    ] {
        let state = apply(name);
        assert!(state.accounts.is_empty(), "{name} accounts");
        assert!(state.folders.is_empty(), "{name} folders");
        assert!(state.tags.is_empty(), "{name} tags");
        assert!(state.rules.is_empty(), "{name} rules");
        assert!(state.messages.is_empty(), "{name} messages");
        assert_eq!(state.active_route, Route::Onboarding, "{name} route");
        assert!(!state.onboarding.can_cancel, "{name} cancel");
        assert!(!state.onboarding.connected, "{name} connected");
        assert_eq!(state.sync_state, SyncState::Idle, "{name} sync state");
        assert!(state.selected_message.is_none(), "{name} selection");
    }
}

#[test]
fn onboarding_scenes_apply_clean_light_theme() {
    for name in [
        "onboarding",
        "onboarding-mobile",
        "onboarding-style",
        "onboarding-connect",
    ] {
        assert_eq!(apply(name).settings.theme, ThemeMode::CleanLight, "{name} theme");
    }
    assert_eq!(apply("onboarding-dark").settings.theme, ThemeMode::SumiDark);
}

#[test]
fn onboarding_scenes_pin_flow_steps() {
    assert_eq!(apply("onboarding").onboarding.step, OnboardingStep::Welcome);
    assert_eq!(apply("onboarding-style").onboarding.step, OnboardingStep::Appearance);
    assert_eq!(apply("onboarding-connect").onboarding.step, OnboardingStep::Connect);
}

#[test]
fn empty_inbox_scene_has_account_and_default_folders_without_messages() {
    let state = apply("empty-inbox");
    assert_eq!(state.accounts.len(), 1);
    assert_eq!(state.folders.len(), 6);
    assert!(state.messages.is_empty());
    assert!(state.tags.is_empty());
    assert!(state.rules.is_empty());
    assert_eq!(state.active_route, Route::Mail);
    assert_eq!(state.settings.theme, ThemeMode::CleanLight);
    assert_eq!(
        state.selected_folder.as_ref().map(|id| id.as_str()),
        Some("acc-hato-inbox")
    );
    assert!(state.selected_message.is_none());
}

#[test]
fn appearance_scene_opens_settings_appearance_with_sample_account() {
    let state = apply("appearance");
    assert_eq!(
        state.active_route,
        Route::Settings(SettingsSection::Appearance)
    );
    assert_eq!(state.settings.theme, ThemeMode::CleanLight);
    assert_eq!(state.settings.density, Density::Spacious);
    assert_eq!(state.accounts.len(), 1);
    assert_eq!(state.accounts[0].email, "lin.zhixia@fastmail.com");
    assert_eq!(state.messages.len(), 5);
    assert!(state.selected_message.is_some());
}

#[test]
fn compact_and_spacious_scenes_share_identical_fictional_mail() {
    let compact = apply("compact-inbox");
    let spacious = apply("spacious-inbox");
    assert_eq!(compact.active_route, Route::Mail);
    assert_eq!(spacious.active_route, Route::Mail);
    assert_eq!(compact.settings.theme, ThemeMode::CleanLight);
    assert_eq!(spacious.settings.theme, ThemeMode::CleanLight);
    assert_eq!(compact.settings.density, Density::Compact);
    assert_eq!(spacious.settings.density, Density::Spacious);
    assert_eq!(compact.accounts, spacious.accounts);
    assert_eq!(compact.folders, spacious.folders);
    assert_eq!(compact.messages, spacious.messages);
    assert_eq!(compact.selected_message, spacious.selected_message);
    assert_eq!(compact.selected_folder, spacious.selected_folder);
    assert_eq!(compact.accounts[0].email, "lin.zhixia@fastmail.com");
    assert_eq!(compact.messages.len(), 5);
    let subjects: Vec<&str> = compact.messages.iter().map(|m| m.subject.as_str()).collect();
    assert!(subjects.contains(&"周五的发布清单已更新"));
    assert!(subjects.contains(&"MIME streaming decoder notes"));
    let mut aligned = compact.clone();
    aligned.settings.density = spacious.settings.density;
    assert_eq!(aligned.settings, spacious.settings);
}

#[test]
fn scenes_are_independent_between_calls() {
    let inbox = apply("empty-inbox");
    let onboarding = apply("onboarding");
    assert_eq!(inbox.accounts.len(), 1);
    assert!(onboarding.accounts.is_empty());
    assert_eq!(inbox.active_route, Route::Mail);
    assert_eq!(onboarding.active_route, Route::Onboarding);
}
