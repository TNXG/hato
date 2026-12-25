mod support;

use hato_domain::{DesktopLayout, FilterTab, MessageId, ThemeMode};
use hato_ui::{AppState, Route, SettingsSection, UiEffect, view};
use rune::{Env, Runtime};
use support::{
    click, demo_state, detail_for, live, rect, refresh, sample_draft, state_with_open_message,
    type_into,
};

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
fn desktop_three_pane_root_renders_tonal_columns_and_handles_clicks() {
    let mut rt = desktop_rt(demo_state());
    assert_eq!(rect(&rt, "hato-root"), [0.0, 0.0, 1280.0, 800.0]);
    let sidebar = rect(&rt, "sidebar-expanded");
    let list = rect(&rt, "list-pane");
    let reader = rect(&rt, "reader-pane");
    assert!((sidebar[2] - 228.0).abs() < 1.0, "sidebar width {sidebar:?}");
    assert!((list[2] - 356.0).abs() < 1.0, "list width {list:?}");
    assert!(reader[2] > 600.0, "reader takes remaining width {reader:?}");
    assert!(reader[0] > list[0] && list[0] > sidebar[0]);

    click(&mut rt, "list-row-m-1");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SelectMessage(MessageId::new("m-1"))]);
    click(&mut rt, "filter-tab-未读");
    assert_eq!(rt.state.filter_tab, FilterTab::Unread);
    click(&mut rt, "sidebar-archive");
    assert_eq!(rt.state.selected_folder.as_ref().map(|f| f.as_str()), Some("archive"));
    click(&mut rt, "titlebar-sync");
    assert!(rt.state.drain_effects().contains(&UiEffect::RefreshInbox));
}

#[test]
fn desktop_horizontal_table_root_stacks_table_above_reader_and_switches() {
    let mut state = demo_state();
    state.settings.layout = DesktopLayout::HorizontalTable;
    let mut rt = desktop_rt(state);
    assert!(rt.presented("table-pane").is_some());
    assert!(rt.presented("reader-pane").is_some());
    assert!(rt.presented("list-pane").is_none());
    let table = rect(&rt, "table-pane");
    let reader = rect(&rt, "reader-pane");
    let sidebar = rect(&rt, "sidebar-expanded");
    assert!((sidebar[2] - 228.0).abs() < 1.0);
    assert!(table[0] >= 227.0 && table[2] > 1000.0, "table width {table:?}");
    assert!(reader[0] >= 227.0 && reader[2] > 1000.0, "reader width {reader:?}");
    assert!(reader[1] >= table[1] + table[3] - 1.0, "reader below table: {table:?} {reader:?}");

    click(&mut rt, "table-row-m-2");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SelectMessage(MessageId::new("m-2"))]);
    click(&mut rt, "table-layout-three-pane");
    assert_eq!(rt.state.settings.layout, DesktopLayout::ThreePane);
    assert!(rt.state.drain_effects().contains(&UiEffect::SaveSettings));
    assert!(rt.presented("list-pane").is_some());
}

#[test]
fn desktop_routes_compose_settings_and_overlays() {
    let mut state = demo_state();
    state.open_compose(sample_draft());
    let mut rt = desktop_rt(state);
    assert!(rt.presented("composer-view").is_some());
    assert!(rt.presented("compose-quoted-original").is_some());
    assert!(rt.presented("compose-attachment-0-att-1").is_some());
    click(&mut rt, "compose-save-draft");
    assert!(rt.state.drain_effects().contains(&UiEffect::SaveDraft(sample_draft())));
    click(&mut rt, "ws-tab-compose-close");
    assert_eq!(rt.state.active_route, Route::Mail);
    assert!(rt.presented("sidebar-expanded").is_some());

    rt.state.open_settings(SettingsSection::FilterRules);
    refresh(&mut rt);
    assert!(rt.presented("settings-root").is_some());
    assert!(rt.presented("settings-editor-body").is_some());
    assert!(rt.presented("rule-row-r-1").is_some());
    click(&mut rt, "settings-back");
    assert_eq!(rt.state.active_route, Route::Mail);

    rt.state.open_command_palette();
    refresh(&mut rt);
    assert!(rt.presented("cmdk-overlay").is_some());
    click(&mut rt, "cmdk-cmd-toggle-theme");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    assert!(!rt.state.command_palette_open);
    assert!(!live(&rt, "cmdk-overlay"));

    rt.state.queue_undo_send(sample_draft());
    refresh(&mut rt);
    assert!(rt.presented("undo-send-toast").is_some());
    click(&mut rt, "undo-send-button");
    assert!(rt.state.undo_send.is_none());
    assert!(matches!(rt.state.active_route, Route::Compose(_)));
}

#[test]
fn mobile_root_routes_inbox_reader_drawer_compose_settings_and_palette() {
    let mut rt = mobile_rt(demo_state());
    assert_eq!(rect(&rt, "hato-root"), [0.0, 0.0, 390.0, 844.0]);
    assert!(live(&rt, "mobile-inbox"));
    assert!(!live(&rt, "sidebar-expanded"));
    assert!(!live(&rt, "mobile-drawer-overlay"));

    click(&mut rt, "mobile-row-m-1");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SelectMessage(MessageId::new("m-1"))]);
    click(&mut rt, "mobile-menu");
    assert!(rt.state.mobile_drawer_open);
    assert!(rt.presented("mobile-drawer-overlay").is_some());
    click(&mut rt, "mobile-folder-row-archive");
    assert_eq!(rt.state.selected_folder.as_ref().map(|f| f.as_str()), Some("archive"));
    assert!(!rt.state.mobile_drawer_open);
    assert!(!live(&rt, "mobile-drawer-overlay"));
    rt.state.selected_folder = None;
    refresh(&mut rt);
    type_into(&mut rt, "mobile-search", "Invoice");
    assert_eq!(rt.state.search_input.text, "Invoice");
    assert_eq!(rt.state.search_query, "Invoice");
    assert!(live(&rt, "mobile-row-m-2"));
    rt.state.set_search_query("");
    refresh(&mut rt);
    click(&mut rt, "mobile-compose-fab");
    assert!(matches!(rt.state.active_route, Route::Compose(_)));
    assert!(rt.presented("composer-view").is_some());

    rt.state.open_settings(SettingsSection::FilterRules);
    refresh(&mut rt);
    assert!(rt.presented("settings-root").is_some());
    rt.state.open_mail();
    rt.state.select_message(detail_for("m-1"));
    refresh(&mut rt);
    assert!(live(&rt, "mobile-reader"));
    assert!(!live(&rt, "mobile-inbox"));
    click(&mut rt, "mobile-reader-back");
    assert!(rt.state.selected_message.is_none());
    assert!(live(&rt, "mobile-inbox"));
}

#[test]
fn mobile_reader_root_reply_and_undo_toast_behave() {
    let mut rt = mobile_rt(state_with_open_message());
    assert!(rt.presented("mobile-reader-action-bar").is_some());
    click(&mut rt, "mobile-action-reply");
    let Route::Compose(draft) = &rt.state.active_route else { panic!("reply should open compose") };
    assert_eq!(draft.in_reply_to.as_ref().map(|id| id.as_str()), Some("m-1"));
    assert!(draft.quoted_original.is_some());

    let mut saved = demo_state();
    saved.queue_undo_send(sample_draft());
    let mut rt = mobile_rt(saved);
    assert!(rt.presented("undo-send-toast").is_some());
    click(&mut rt, "undo-send-button");
    assert!(matches!(rt.state.active_route, Route::Compose(_)));
    assert!(rt.state.drain_effects().is_empty());
}

#[test]
fn enforces_mobile_breakpoint_boundary() {
    let mut rt = Runtime::new(demo_state(), view, (720.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "sidebar-expanded"));
    assert!(!live(&rt, "mobile-inbox"));
    let mut narrow = Runtime::new(demo_state(), view, (719.0, 800.0), Env::new(false, 1.0));
    narrow.frame(0.0);
    assert!(live(&narrow, "mobile-inbox"));
    assert!(!live(&narrow, "sidebar-expanded"));
}
