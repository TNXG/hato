#![forbid(unsafe_code)]
//! Named headless scenes for Rune `AppSpec` snapshots.
//!
//! Every scene hydrates from a clean `MailStore::open_in_memory()`; onboarding scenes start
//! empty and inbox scenes use the fixed fictional fixtures in [`fixtures`].

#[path = "scenes/fixtures.rs"]
mod fixtures;

use hato_domain::{Account, AccountId, ProtocolKind, ThemeMode};
use hato_ui::{AppState, SettingsSection};

use crate::controller::HatoController;

/// Every scene name accepted by `--scene`, in display order.
#[allow(clippy::type_complexity)]
pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("onboarding", onboarding),
    ("onboarding-dark", onboarding_dark),
    ("onboarding-mobile", onboarding_mobile),
    ("onboarding-style", onboarding_style),
    ("onboarding-connect", onboarding_connect),
    ("empty-inbox", empty_inbox),
    ("appearance", appearance),
    ("compact-inbox", compact_inbox),
    ("spacious-inbox", spacious_inbox),
];

fn empty_controller() -> HatoController {
    HatoController::open_in_memory().expect("open in-memory mail store")
}

fn onboarding_state(theme: ThemeMode) -> AppState {
    let controller = empty_controller();
    let mut settings = controller.store().load_settings().expect("load settings");
    settings.theme = theme;
    controller.store().save_settings(&settings).expect("save settings");
    controller.hydrate().expect("hydrate empty mail store")
}

fn onboarding(state: &mut AppState) {
    *state = onboarding_state(ThemeMode::CleanLight);
}

fn onboarding_dark(state: &mut AppState) {
    *state = onboarding_state(ThemeMode::SumiDark);
}

fn onboarding_mobile(state: &mut AppState) {
    *state = onboarding_state(ThemeMode::CleanLight);
}

fn onboarding_style(state: &mut AppState) {
    let mut next = onboarding_state(ThemeMode::CleanLight);
    next.start_onboarding_setup();
    *state = next;
}

fn onboarding_connect(state: &mut AppState) {
    let mut next = onboarding_state(ThemeMode::CleanLight);
    next.open_onboarding_connect();
    *state = next;
}

fn empty_inbox(state: &mut AppState) {
    let controller = empty_controller();
    let account = Account {
        id: AccountId::new("acc-hato"),
        display_name: "Hato".to_owned(),
        email: "hato@example.com".to_owned(),
        protocol: ProtocolKind::LocalOnly,
        signature: String::new(),
        server: None,
    };
    controller
        .store()
        .upsert_account(&account)
        .expect("insert empty-inbox account");
    controller
        .store()
        .ensure_default_folders(&account.id)
        .expect("create default folders");
    *state = controller.hydrate().expect("hydrate empty inbox");
}

fn appearance(state: &mut AppState) {
    let mut next = fixtures::inbox_state(ThemeMode::CleanLight, hato_domain::Density::Spacious);
    next.open_settings(SettingsSection::Appearance);
    *state = next;
}

fn compact_inbox(state: &mut AppState) {
    *state = fixtures::inbox_state(ThemeMode::CleanLight, hato_domain::Density::Compact);
}

fn spacious_inbox(state: &mut AppState) {
    *state = fixtures::inbox_state(ThemeMode::CleanLight, hato_domain::Density::Spacious);
}
