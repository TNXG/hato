mod support;

use hato_domain::{DesktopLayout, MessageId, ThemeMode};
use hato_ui::views::compose::overlays::{command_palette_overlay, undo_send_toast};
use hato_ui::views::compose::composer_view;
use hato_ui::{AppState, Route, SettingsSection, UiEffect, palette};
use rune::{Cx, El, Env, Runtime, col, el};
use support::{click, demo_state, live, sample_draft, state_with_open_message, type_into};

fn composer_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    match &state.active_route {
        Route::Compose(draft) => composer_view(state, draft, &palette(state.settings.theme)),
        _ => el().key("compose-inactive"),
    }
}

fn palette_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    el()
        .key("stage")
        .size(1000.0, 700.0)
        .fill(palette(state.settings.theme).sidebar)
        .child(command_palette_overlay(state, &palette(state.settings.theme)))
}

fn toast_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    let p = palette(state.settings.theme);
    let child = undo_send_toast(state, &p).unwrap_or_else(|| el().key("toast-absent"));
    col().key("stage").size(500.0, 400.0).child(child)
}

#[test]
fn composer_view_renders_quoted_draft_and_handles_widget_clicks() {
    let mut state = demo_state();
    state.open_compose(sample_draft());
    let mut rt = Runtime::new(state, composer_stage, (1100.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for key in [
        "composer-view", "workspace-tabs", "ws-tab-inbox", "ws-tab-compose",
        "ws-tab-compose-close", "ws-tab-settings", "compose-toolbar", "compose-send",
        "compose-save-draft", "compose-pgp-encrypt", "compose-pgp-sign", "compose-cmdk-trigger",
        "compose-header", "compose-from-row", "compose-to-row", "compose-cc-row",
        "compose-subject-row", "compose-format-bar", "compose-body-scroll",
        "compose-quoted-original", "compose-attachments-dock", "compose-attachment-0-att-1",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    click(&mut rt, "compose-pgp-encrypt");
    let Route::Compose(draft) = &rt.state.active_route else { panic!("compose route") };
    assert!(draft.pgp_encrypt);
    click(&mut rt, "compose-pgp-encrypt");
    let Route::Compose(draft) = &rt.state.active_route else { panic!("compose route") };
    assert!(!draft.pgp_encrypt);
    click(&mut rt, "compose-pgp-sign");
    let Route::Compose(draft) = &rt.state.active_route else { panic!("compose route") };
    assert!(!draft.pgp_sign);
    let saved = draft.clone();
    click(&mut rt, "compose-save-draft");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveDraft(saved)]);
    click(&mut rt, "compose-cmdk-trigger");
    assert!(rt.state.command_palette_open);
    rt.state.close_command_palette();
    support::refresh(&mut rt);
    click(&mut rt, "ws-tab-settings");
    assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::FilterRules));
    assert!(live(&rt, "compose-inactive"));
}

#[test]
fn composer_real_text_inputs_edit_draft_and_send_updated_fields() {
    let mut draft = sample_draft();
    draft.to.clear();
    draft.cc.clear();
    draft.subject.clear();
    draft.body_markdown.clear();
    let mut state = demo_state();
    state.open_compose(draft);
    let mut rt = Runtime::new(state, composer_stage, (1100.0, 900.0), Env::new(false, 1.0));
    rt.frame(0.0);
    type_into(&mut rt, "compose-to-input", "aoi@example.org");
    type_into(&mut rt, "compose-subject-input", "Hello");
    type_into(&mut rt, "compose-body-input", "Body text");
    assert_eq!(rt.state.compose_to.text, "aoi@example.org");
    assert_eq!(rt.state.compose_subject.text, "Hello");
    assert_eq!(rt.state.compose_body.text, "Body text");
    let Route::Compose(draft) = &rt.state.active_route else { panic!("compose route") };
    assert_eq!(draft.to.len(), 1);
    assert_eq!(draft.to[0].address, "aoi@example.org");
    assert_eq!(draft.subject, "Hello");
    assert_eq!(draft.body_markdown, "Body text");
    click(&mut rt, "compose-send");
    let effects = rt.state.drain_effects();
    let UiEffect::SendDraft(sent) = effects.first().expect("send effect") else {
        panic!("send draft effect expected");
    };
    assert_eq!(sent.subject, "Hello");
    assert_eq!(sent.body_markdown, "Body text");
    assert_eq!(sent.to.len(), 1);
}

#[test]
fn composer_send_queues_undo_send_and_close_returns_to_mail() {
    let mut state = demo_state();
    state.open_compose(sample_draft());
    let mut rt = Runtime::new(state, composer_stage, (1100.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "compose-send");
    assert_eq!(rt.state.active_route, Route::Mail);
    assert_eq!(rt.state.undo_send.as_ref().map(|t| t.seconds_left), Some(5));
    assert!(rt.state.drain_effects().contains(&UiEffect::SendDraft(sample_draft())));
    let mut state = demo_state();
    state.open_compose(sample_draft());
    let mut rt = Runtime::new(state, composer_stage, (1100.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "ws-tab-compose-close");
    assert_eq!(rt.state.active_route, Route::Mail);
    assert!(live(&rt, "compose-inactive"));

    let mut state = demo_state();
    state.open_compose(sample_draft());
    let mut rt = Runtime::new(state, composer_stage, (1100.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "ws-tab-inbox");
    assert_eq!(rt.state.active_route, Route::Mail);
    assert!(live(&rt, "compose-inactive"));
}

#[test]
fn command_palette_lists_filters_and_runs_commands() {
    let mut state = demo_state();
    state.open_command_palette();
    let mut rt = Runtime::new(state, palette_stage, (1000.0, 700.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for key in [
        "cmdk-overlay", "cmdk-scrim", "cmdk-panel", "cmdk-query-bar", "cmdk-results",
        "cmdk-cmd-filter-rules", "cmdk-cmd-toggle-sidebar", "cmdk-cmd-toggle-layout",
        "cmdk-cmd-toggle-theme", "cmdk-cmd-archive-current", "cmdk-cmd-open-settings",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert!(!live(&rt, "cmdk-empty"));
    click(&mut rt, "cmdk-cmd-toggle-layout");
    assert_eq!(rt.state.settings.layout, DesktopLayout::HorizontalTable);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    assert!(!rt.state.command_palette_open);

    let mut state = demo_state();
    state.open_command_palette();
    state.set_command_palette_query("不存在的命令");
    let mut rt = Runtime::new(state, palette_stage, (1000.0, 700.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "cmdk-empty"));
    assert!(!live(&rt, "cmdk-cmd-toggle-theme"));
}

#[test]
fn command_palette_commands_mutate_state_and_queue_effects() {
    for (key, check) in [
        ("cmdk-cmd-filter-rules", 0usize),
        ("cmdk-cmd-toggle-sidebar", 1),
        ("cmdk-cmd-toggle-theme", 2),
        ("cmdk-cmd-open-settings", 3),
    ] {
        let mut state = demo_state();
        state.open_command_palette();
        let mut rt = Runtime::new(state, palette_stage, (1000.0, 700.0), Env::new(false, 1.0));
        rt.frame(0.0);
        click(&mut rt, key);
        assert!(!rt.state.command_palette_open, "{key} closes palette");
        match check {
            0 | 3 => {
                assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::FilterRules));
                assert!(rt.state.drain_effects().is_empty(), "{key} must not save settings");
            }
            1 => {
                assert!(rt.state.settings.sidebar_collapsed);
                assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
            }
            _ => {
                assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
                assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
            }
        }
    }
    let mut state = demo_state();
    state.open_command_palette();
    let mut rt = Runtime::new(state, palette_stage, (1000.0, 700.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "cmdk-cmd-archive-current");
    assert!(rt.state.status_notice.is_some());
    assert!(!rt.state.command_palette_open);

    let mut state = state_with_open_message();
    state.open_command_palette();
    let mut rt = Runtime::new(state, palette_stage, (1000.0, 700.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "cmdk-cmd-archive-current");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::ArchiveMessage(MessageId::new("m-1"))]);
    assert!(!rt.state.command_palette_open);
}

#[test]
fn command_palette_query_and_scrim_behave() {
    let mut state = demo_state();
    state.open_command_palette();
    state.set_command_palette_query("主题");
    let mut rt = Runtime::new(state, palette_stage, (1000.0, 700.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "cmdk-cmd-toggle-theme"));
    assert!(!live(&rt, "cmdk-cmd-filter-rules"));
    click(&mut rt, "cmdk-cmd-toggle-theme");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    assert!(!rt.state.command_palette_open);
    rt.state.open_command_palette();
    support::refresh(&mut rt);
    click(&mut rt, "cmdk-cmd-toggle-theme");
    assert_eq!(rt.state.settings.theme, ThemeMode::CleanLight);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);

    let mut state = demo_state();
    state.open_command_palette();
    let mut rt = Runtime::new(state, palette_stage, (1000.0, 700.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt.pointer_down(20.0, 650.0);
    rt.pointer_up(20.0, 650.0);
    rt.frame(0.016);
    assert!(!rt.state.command_palette_open);
    assert_eq!(rt.state.settings.theme, ThemeMode::CleanLight);
}

#[test]
fn command_palette_theme_toggle_restores_last_light_scheme() {
    let mut state = demo_state();
    state.set_theme(ThemeMode::GraphiteSeal);
    state.open_command_palette();
    let mut rt = Runtime::new(state, palette_stage, (1000.0, 700.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "cmdk-cmd-toggle-theme");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    rt.state.open_command_palette();
    support::refresh(&mut rt);
    click(&mut rt, "cmdk-cmd-toggle-theme");
    assert_eq!(rt.state.settings.theme, ThemeMode::GraphiteSeal);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
}

#[test]
fn undo_send_toast_cancels_and_reopens_draft() {
    let mut state = demo_state();
    assert!(undo_send_toast(&state, &palette(state.settings.theme)).is_none());
    state.queue_undo_send(sample_draft());
    let mut rt = Runtime::new(state, toast_stage, (500.0, 400.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "undo-send-toast"));
    assert!(live(&rt, "undo-send-button"));
    click(&mut rt, "undo-send-button");
    assert!(rt.state.undo_send.is_none());
    assert!(!live(&rt, "undo-send-toast"));
    let Route::Compose(draft) = &rt.state.active_route else { panic!("draft reopened") };
    assert_eq!(draft.id, "draft-1");
}
