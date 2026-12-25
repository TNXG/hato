mod support;

use hato_domain::{ConditionField, ConditionOp, Density, DesktopLayout, MatchMode, ThemeMode};
use hato_ui::views::settings::settings_view;
use hato_ui::{AppState, Route, SettingsSection, UiEffect, palette};
use rune::{Cx, El, Env, Runtime};
use support::{click, demo_state, element, live, rect, sample_rule, type_into};

fn settings_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    settings_view(state, &palette(state.settings.theme), false)
}

fn open_settings_state() -> AppState {
    let mut state = demo_state(); state.open_settings(SettingsSection::FilterRules); state
}

fn live_count(rt: &Runtime<AppState>, key: &str) -> usize {
    rt.elements()
        .into_iter()
        .filter(|el| !el.exiting && el.key.as_deref() == Some(key))
        .count()
}

#[test]
fn settings_view_renders_all_panes_and_appearance_controls() {
    let mut rt = Runtime::new(open_settings_state(), settings_stage, (1600.0, 1600.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for key in [
        "settings-root", "settings-nav", "settings-back", "settings-nav-body",
        "settings-nav-accounts", "settings-nav-rules", "settings-nav-appearance",
        "settings-rules-list", "settings-rules-header", "settings-rules-new",
        "settings-rules-scroll", "rule-row-r-1", "rule-text-r-1", "rule-switch-r-1",
        "settings-editor", "settings-editor-body", "settings-section-name",
        "rule-match-mode", "rule-match-all", "rule-match-any",
        "settings-section-conditions", "rule-condition-0", "rule-condition-remove-0",
        "rule-add-condition", "settings-section-actions", "rule-action-0",
        "rule-action-remove-0", "rule-add-mark-read", "rule-add-star", "rule-add-stop",
        "settings-section-timing", "rule-timing-receive-switch", "rule-timing-sent-switch",
        "rule-footer-actions", "rule-run-now", "rule-delete", "rule-save", "settings-editor-storage-footer",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    for key in [
        "settings-theme-toggle", "settings-layout-toggle", "settings-nav-storage",
        "settings-nav-pgp", "settings-nav-shortcuts", "theme-sumi-dark", "layout-three-pane",
    ] {
        assert!(!live(&rt, key), "unexpected key on rules pane: {key}");
    }
    click(&mut rt, "settings-nav-appearance");
    assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::Appearance));
    for key in [
        "settings-appearance-pane", "settings-appearance-scroll", "settings-appearance-content",
        "appearance-controls", "appearance-theme-segment", "appearance-density-segment",
        "theme-clean-light", "theme-graphite-seal", "theme-washi-light", "theme-sumi-dark",
        "density-spacious", "density-compact", "appearance-preview",
        "appearance-preview-row-0", "appearance-preview-reader",
        "settings-appearance-layout", "layout-three-pane", "layout-horizontal-table",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert_eq!(live_count(&rt, "theme-sumi-dark"), 1, "scheme controls must not repeat in nav");
    assert_eq!(live_count(&rt, "density-compact"), 1);
    assert_eq!(element(&rt, "theme-clean-light").role, "radio");
    assert_eq!(element(&rt, "theme-graphite-seal").label.as_deref(), Some("石墨朱印"));
    click(&mut rt, "theme-sumi-dark");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    rt.pointer_move(-10.0, -10.0);
    for _ in 0..30 { rt.frame(0.016); }
    assert_eq!(element(&rt, "appearance-preview-reader").fill, palette(ThemeMode::SumiDark).reading);
    click(&mut rt, "theme-sumi-dark");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    assert!(rt.state.drain_effects().is_empty(), "re-selecting the active scheme must not save");
    click(&mut rt, "theme-washi-light");
    assert_eq!(rt.state.settings.theme, ThemeMode::WashiLight);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    click(&mut rt, "density-compact");
    assert_eq!(rt.state.settings.density, Density::Compact);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    click(&mut rt, "density-compact");
    assert_eq!(rt.state.settings.density, Density::Compact);
    assert!(rt.state.drain_effects().is_empty());
    click(&mut rt, "density-spacious");
    assert_eq!(rt.state.settings.density, Density::Spacious);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    let list = rect(&rt, "appearance-preview-list");
    let reader = rect(&rt, "appearance-preview-reader");
    assert!(list[0] + list[2] <= reader[0] + 1.0, "three-pane reader sits beside the list");
    assert!(!live(&rt, "appearance-preview-table"));
    click(&mut rt, "layout-horizontal-table");
    assert_eq!(rt.state.settings.layout, DesktopLayout::HorizontalTable);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    assert!(!live(&rt, "appearance-preview-list"));
    let table = rect(&rt, "appearance-preview-table");
    let reader = rect(&rt, "appearance-preview-reader");
    assert!(table[1] + table[3] <= reader[1] + 1.0, "table reader sits beneath message rows");
    assert!((table[0] - reader[0]).abs() < 1.0);
    assert!((table[2] - reader[2]).abs() < 1.0);
    assert!(live(&rt, "appearance-preview-table-header"));
    assert!(live(&rt, "appearance-preview-table-row-0"));
    click(&mut rt, "layout-horizontal-table");
    assert!(rt.state.drain_effects().is_empty());
    click(&mut rt, "layout-three-pane");
    assert_eq!(rt.state.settings.layout, DesktopLayout::ThreePane);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    assert!(live(&rt, "appearance-preview-list"));
    assert!(!live(&rt, "appearance-preview-table"));
    click(&mut rt, "settings-nav-rules");
    assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::FilterRules));
    click(&mut rt, "settings-nav-accounts");
    assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::Accounts));
    click(&mut rt, "settings-back");
    assert_eq!(rt.state.active_route, Route::Mail);
}

#[test]
fn table_layout_preview_uses_the_selected_theme_and_density() {
    for theme in [ThemeMode::CleanLight, ThemeMode::SumiDark] {
        let render = |density| {
            let mut state = demo_state();
            state.open_settings(SettingsSection::Appearance);
            state.settings.layout = DesktopLayout::HorizontalTable;
            state.settings.theme = theme;
            state.settings.density = density;
            let mut rt = Runtime::new(state, settings_stage, (1600.0, 1600.0), Env::new(false, 1.0));
            rt.frame(0.0);
            rt
        };
        let spacious = render(Density::Spacious);
        let compact = render(Density::Compact);
        for rt in [&spacious, &compact] {
            assert_eq!(element(rt, "appearance-preview-table").fill, palette(theme).list);
            assert_eq!(element(rt, "appearance-preview-reader").fill, palette(theme).reading);
            assert_eq!(element(rt, "appearance-preview-table-row-0").fill, palette(theme).selected);
            assert!(!live(rt, "appearance-preview-list"));
        }
        assert!(
            rect(&compact, "appearance-preview-table-row-0")[3]
                < rect(&spacious, "appearance-preview-table-row-0")[3],
            "compact density must tighten table rows",
        );
    }
}

#[test]
fn settings_rule_row_selects_and_switch_toggles_enabled() {
    let mut rt = Runtime::new(open_settings_state(), settings_stage, (1600.0, 1600.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert_eq!(rt.state.selected_rule_id, None);
    click(&mut rt, "rule-row-r-1");
    assert_eq!(rt.state.selected_rule_id.as_ref().map(|r| r.as_str()), Some("r-1"));
    click(&mut rt, "rule-switch-r-1");
    assert!(!rt.state.rules[0].enabled);
    let effects = rt.state.drain_effects();
    assert_eq!(effects, vec![UiEffect::SaveRule(rt.state.rules[0].clone())]);
    click(&mut rt, "rule-switch-r-1");
    assert!(rt.state.rules[0].enabled);
    assert!(rt.state.drain_effects().contains(&UiEffect::SaveRule(rt.state.rules[0].clone())));
}

#[test]
fn settings_editor_edits_match_conditions_actions_timing_and_footer() {
    let mut rt = Runtime::new(open_settings_state(), settings_stage, (1600.0, 1800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "rule-match-any");
    assert_eq!(rt.state.rules[0].match_mode, MatchMode::Any);
    click(&mut rt, "rule-match-all");
    assert_eq!(rt.state.rules[0].match_mode, MatchMode::All);
    click(&mut rt, "rule-add-condition");
    assert_eq!(rt.state.rules[0].conditions.len(), 2);
    assert_eq!(rt.state.rules[0].conditions[1].field, ConditionField::Subject);
    assert_eq!(rt.state.rules[0].conditions[1].op, ConditionOp::Contains);
    click(&mut rt, "rule-condition-remove-1");
    assert_eq!(rt.state.rules[0].conditions.len(), 1);
    click(&mut rt, "rule-add-star");
    assert_eq!(rt.state.rules[0].actions.len(), 2);
    click(&mut rt, "rule-add-star");
    assert_eq!(rt.state.rules[0].actions.len(), 2, "duplicate action ignored");
    click(&mut rt, "rule-add-stop");
    assert_eq!(rt.state.rules[0].actions.len(), 3);
    click(&mut rt, "rule-action-remove-1");
    assert_eq!(rt.state.rules[0].actions.len(), 2);
    assert!(rt.state.rules[0].apply_on_receive);
    assert!(!rt.state.rules[0].apply_on_sent);
    click(&mut rt, "rule-timing-receive-switch");
    assert!(!rt.state.rules[0].apply_on_receive);
    click(&mut rt, "rule-timing-sent-switch");
    assert!(rt.state.rules[0].apply_on_sent);
    click(&mut rt, "rule-run-now");
    assert!(rt.state.drain_effects().contains(&UiEffect::RunRulesNow));
    click(&mut rt, "rule-save");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveRule(rt.state.rules[0].clone())]);
}

#[test]
fn settings_rules_list_creates_and_deletes_rules() {
    let mut rt = Runtime::new(open_settings_state(), settings_stage, (1600.0, 1600.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "settings-rules-new");
    assert_eq!(rt.state.rules.len(), 2);
    assert_eq!(rt.state.selected_rule_id.as_ref().map(|r| r.as_str()), Some("rule-local-2"));
    assert!(live(&rt, "rule-row-rule-local-2"));
    click(&mut rt, "rule-delete");
    assert_eq!(rt.state.rules.len(), 1);
    assert_eq!(rt.state.rules[0].id, sample_rule().id);
    assert_eq!(rt.state.selected_rule_id.as_ref().map(|r| r.as_str()), Some("r-1"));
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::DeleteRule(hato_domain::RuleId::new("rule-local-2"))]);
    assert!(!live(&rt, "rule-row-rule-local-2"));
}

#[test]
fn settings_accounts_pane_syncs_adds_and_removes_accounts() {
    let mut state = demo_state(); state.open_settings(SettingsSection::Accounts);
    let mut rt = Runtime::new(state, hato_ui::view, (1200.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for key in [
        "settings-accounts-pane", "settings-accounts-header", "settings-accounts-list",
        "settings-account-row-acc-1", "settings-account-sync-acc-1",
        "settings-account-remove-acc-1", "settings-accounts-add",
        "settings-oauth-sync-section", "settings-oauth-sync-preferences",
        "settings-oauth-sync-auto", "settings-oauth-sync-http", "settings-oauth-sync-imap",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert_eq!(element(&rt, "settings-oauth-sync-auto").role, "radio");
    assert_eq!(element(&rt, "settings-oauth-sync-http").label.as_deref(), Some("HTTP API"));
    click(&mut rt, "settings-oauth-sync-http");
    assert_eq!(
        rt.state.settings.oauth_sync_preference,
        hato_domain::OAuthSyncPreference::Http
    );
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    click(&mut rt, "settings-oauth-sync-http");
    assert!(rt.state.drain_effects().is_empty(), "active preference must not save again");
    click(&mut rt, "settings-oauth-sync-imap");
    assert_eq!(
        rt.state.settings.oauth_sync_preference,
        hato_domain::OAuthSyncPreference::ImapSmtp
    );
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    click(&mut rt, "settings-account-sync-acc-1");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SyncAccount(hato_domain::AccountId::new("acc-1"))]);
    click(&mut rt, "settings-account-remove-acc-1");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::RemoveAccount(hato_domain::AccountId::new("acc-1"))]);
    click(&mut rt, "settings-accounts-add");
    assert_eq!(rt.state.active_route, Route::Onboarding);
    assert!(rt.state.onboarding.can_cancel);
    assert_eq!(rt.state.onboarding.step, hato_ui::OnboardingStep::Connect);
    assert!(live(&rt, "onboarding-email"));
    click(&mut rt, "onboarding-cancel");
    assert_eq!(rt.state.active_route, Route::Mail);
    let mut empty = demo_state(); empty.accounts.clear();
    empty.open_settings(SettingsSection::Accounts);
    let mut rt = Runtime::new(empty, hato_ui::view, (1200.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "settings-accounts-empty"));
}

#[test]
fn settings_appearance_section_renders_and_rule_editor_accepts_real_input() {
    let mut state = demo_state(); state.open_settings(SettingsSection::Appearance);
    let mut rt = Runtime::new(state, settings_stage, (1200.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "settings-appearance-pane"));
    assert!(live(&rt, "settings-nav-appearance"));
    assert!(live(&rt, "appearance-preview"));
    click(&mut rt, "settings-nav-rules");
    assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::FilterRules));
    let mut state = demo_state();
    state.rules[0].name.clear();
    state.rules[0].conditions[0].value.clear();
    state.open_settings(SettingsSection::FilterRules);
    let mut rt = Runtime::new(state, settings_stage, (1600.0, 1600.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "rule-name-input"));
    assert!(live(&rt, "rule-value-input"));
    type_into(&mut rt, "rule-name-input", "Newsletter");
    assert_eq!(rt.state.rules[0].name, "Newsletter");
    type_into(&mut rt, "rule-value-input", "digest");
    assert_eq!(rt.state.rules[0].conditions[0].value, "digest");
}

#[test]
fn settings_empty_rules_state_creates_first_rule() {
    let mut state = demo_state();
    state.rules.clear();
    state.open_settings(SettingsSection::FilterRules);
    let mut rt = Runtime::new(state, settings_stage, (1600.0, 1200.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "settings-editor-empty"));
    assert!(!live(&rt, "settings-editor-body"));
    click(&mut rt, "settings-rules-new");
    assert_eq!(rt.state.rules.len(), 1);
    assert_eq!(rt.state.rules[0].id.as_str(), "rule-local-1");
    assert_eq!(rt.state.selected_rule_id.as_ref().map(|r| r.as_str()), Some("rule-local-1"));
    assert!(live(&rt, "settings-editor-body"));
}

#[test]
fn settings_mobile_navigates_sections_and_keeps_controls_usable() {
    let mut state = demo_state(); state.open_settings(SettingsSection::Appearance);
    let mut rt = Runtime::new(state, hato_ui::view, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for key in [
        "settings-root", "settings-mobile-header", "settings-back", "settings-mobile-tabs",
        "settings-nav-accounts", "settings-nav-rules", "settings-nav-appearance",
        "settings-appearance-pane", "appearance-controls", "appearance-preview",
        "theme-clean-light", "theme-graphite-seal", "theme-washi-light", "theme-sumi-dark",
        "density-spacious", "density-compact", "layout-three-pane", "layout-horizontal-table",
    ] {
        assert!(live(&rt, key), "missing mobile key {key}");
    }
    for key in [
        "settings-back", "settings-mobile-tabs", "theme-clean-light", "theme-graphite-seal",
        "theme-washi-light", "theme-sumi-dark", "density-spacious", "density-compact",
        "layout-three-pane", "layout-horizontal-table", "settings-appearance-layout", "appearance-preview",
    ] {
        let r = rect(&rt, key);
        assert!(r[0] >= -0.5 && r[0] + r[2] <= 390.5, "{key} overflows narrow viewport: {r:?}");
    }
    assert!(!live(&rt, "settings-nav"), "mobile settings has no desktop sidebar");
    assert!((rect(&rt, "appearance-preview")[3] - 215.0).abs() < 0.6);
    for key in [
        "theme-clean-light", "theme-graphite-seal", "theme-washi-light", "theme-sumi-dark",
        "density-spacious", "density-compact", "layout-three-pane", "layout-horizontal-table",
        "settings-nav-accounts", "settings-nav-rules", "settings-nav-appearance", "settings-back",
    ] {
        assert!(rect(&rt, key)[3] >= 44.0, "{key} touch target too short");
    }
    click(&mut rt, "theme-graphite-seal");
    assert_eq!(rt.state.settings.theme, ThemeMode::GraphiteSeal);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    click(&mut rt, "density-compact");
    assert_eq!(rt.state.settings.density, Density::Compact);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    click(&mut rt, "layout-horizontal-table");
    assert_eq!(rt.state.settings.layout, DesktopLayout::HorizontalTable);
    assert!(rt.state.drain_effects().contains(&UiEffect::SaveSettings));
    assert!(!live(&rt, "appearance-preview-list"));
    for key in ["appearance-preview-table", "appearance-preview-table-header", "appearance-preview-reader"] {
        let r = rect(&rt, key);
        assert!(r[0] >= -0.5 && r[0] + r[2] <= 390.5, "{key} overflows mobile preview: {r:?}");
    }
    let table = rect(&rt, "appearance-preview-table");
    let reader = rect(&rt, "appearance-preview-reader");
    assert!(table[1] + table[3] <= reader[1] + 1.0);
    click(&mut rt, "layout-three-pane");
    assert!(live(&rt, "appearance-preview-list"));
    assert!(!live(&rt, "appearance-preview-table"));
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    click(&mut rt, "settings-nav-accounts");
    assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::Accounts));
    assert!(live(&rt, "settings-accounts-pane"));
    assert!(live(&rt, "settings-account-row-acc-1"));
    for key in [
        "settings-oauth-sync-auto", "settings-oauth-sync-http", "settings-oauth-sync-imap",
    ] {
        assert!(rect(&rt, key)[3] >= 44.0, "{key} touch target too short");
    }
    click(&mut rt, "settings-oauth-sync-http");
    assert_eq!(
        rt.state.settings.oauth_sync_preference,
        hato_domain::OAuthSyncPreference::Http
    );
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    let sync = rect(&rt, "settings-account-sync-acc-1");
    assert!(sync[0] + sync[2] <= 390.5, "sync action overflows narrow viewport");
    click(&mut rt, "settings-account-sync-acc-1");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SyncAccount(hato_domain::AccountId::new("acc-1"))]);
    click(&mut rt, "settings-nav-rules");
    assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::FilterRules));
    for key in ["settings-rules-list", "settings-rules-new", "rule-row-r-1", "settings-editor"] {
        assert!(live(&rt, key), "missing mobile rules key {key}");
    }
    click(&mut rt, "rule-switch-r-1");
    assert!(!rt.state.rules[0].enabled);
    assert!(matches!(rt.state.drain_effects().as_slice(), [UiEffect::SaveRule(_)]));
    click(&mut rt, "settings-rules-new");
    assert_eq!(rt.state.rules.len(), 2);
    assert!(live(&rt, "rule-row-rule-local-2"));
    assert!(live(&rt, "settings-editor-body"));
    click(&mut rt, "settings-back");
    assert_eq!(rt.state.active_route, Route::Mail);
}
