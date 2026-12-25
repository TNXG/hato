mod support;

use hato_domain::{Density, DesktopLayout, FilterTab, MessageId, ThemeMode};
use hato_ui::{AppState, UiEffect, palette, view};
use rune::{Color, Env, Runtime};
use support::{click, demo_state, element, live, rect, refresh, state_with_open_message, type_into};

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

fn compact(state: &mut AppState) {
    state.settings.density = Density::Compact;
}

#[test]
fn compact_three_pane_tightens_sidebar_list_and_reader_without_changing_widths() {
    let spacious_rt = desktop_rt(state_with_open_message());
    let mut compact_state = state_with_open_message();
    compact(&mut compact_state);
    let compact_rt = desktop_rt(compact_state);

    let p = palette(ThemeMode::CleanLight);
    for rt in [&spacious_rt, &compact_rt] {
        assert_eq!(rect(rt, "sidebar-expanded")[2], 228.0);
        assert_eq!(rect(rt, "list-pane")[2], 356.0);
        assert!(rect(rt, "reader-pane")[2] > 600.0);
        assert_eq!(element(rt, "sidebar-unified-inbox").fill, p.selected);
        assert_eq!(element(rt, "list-row-m-1").fill, p.selected);
        assert_eq!(element(rt, "list-row-bar-m-1").fill, p.accent);
    }

    let nav_gap = rect(&spacious_rt, "sidebar-unified-inbox")[3]
        - rect(&compact_rt, "sidebar-unified-inbox")[3];
    assert!(nav_gap >= 3.0, "sidebar nav rows tighten, saved {nav_gap}");
    let row_gap = rect(&spacious_rt, "list-row-m-1")[3] - rect(&compact_rt, "list-row-m-1")[3];
    assert!(row_gap >= 12.0, "list rows tighten and drop snippet, saved {row_gap}");

    assert!(live(&spacious_rt, "list-snippet-m-1"));
    assert!(!live(&compact_rt, "list-snippet-m-1"), "compact hides list snippets");
    assert_eq!(element(&spacious_rt, "list-unread-dot-m-1").radius, 2.5);
    assert_eq!(element(&compact_rt, "list-unread-dot-m-1").radius, 1.0);

    let spacious_inset = rect(&spacious_rt, "reader-attachments")[0]
        - rect(&spacious_rt, "reader-pane")[0];
    let compact_inset =
        rect(&compact_rt, "reader-attachments")[0] - rect(&compact_rt, "reader-pane")[0];
    assert!((spacious_inset - 24.0).abs() < 0.5, "spacious inset {spacious_inset}");
    assert!((compact_inset - 18.0).abs() < 0.5, "compact inset {compact_inset}");
    assert!(rect(&compact_rt, "reader-header")[3] < rect(&spacious_rt, "reader-header")[3]);
    assert!(rect(&compact_rt, "reader-reply")[3] < rect(&spacious_rt, "reader-reply")[3]);

    let list_scroll = element(&compact_rt, "list-rows");
    assert_eq!(list_scroll.scroll_axes, [false, true]);
    assert_eq!(element(&compact_rt, "reader-scroll").scroll_axes, [false, true]);
}

#[test]
fn compact_views_keep_all_interactions_working() {
    let mut state = state_with_open_message();
    compact(&mut state);
    let mut rt = desktop_rt(state);
    let p = palette(ThemeMode::CleanLight);
    assert_eq!(element(&rt, "reader-pane").fill, p.reading);
    assert_eq!(element(&rt, "reader-quotes-toggle").fill, Color::TRANSPARENT);

    click(&mut rt, "list-row-m-2");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SelectMessage(MessageId::new("m-2"))]);
    click(&mut rt, "filter-tab-未读");
    assert_eq!(rt.state.filter_tab, FilterTab::Unread);
    assert!(live(&rt, "list-row-m-1"));
    click(&mut rt, "reader-quotes-toggle");
    assert!(rt.state.quotes_expanded);
    assert!(live(&rt, "reader-quotes-body"));
    click(&mut rt, "reader-show-images");
    assert!(rt.state.show_remote_images);
    click(&mut rt, "reader-star");
    click(&mut rt, "reader-archive");
    click(&mut rt, "reader-trash");
    let effects = rt.state.drain_effects();
    assert!(effects.contains(&UiEffect::ToggleStar(MessageId::new("m-1"))));
    assert!(effects.contains(&UiEffect::ArchiveMessage(MessageId::new("m-1"))));
    assert!(effects.contains(&UiEffect::DeleteMessage(MessageId::new("m-1"))));
    click(&mut rt, "sidebar-drafts");
    assert_eq!(rt.state.selected_folder.as_ref().map(|f| f.as_str()), Some("drafts"));
}

#[test]
fn compact_table_tightens_header_rows_and_keeps_controls() {
    let mut spacious = demo_state();
    spacious.settings.layout = DesktopLayout::HorizontalTable;
    let spacious_rt = desktop_rt(spacious);
    let mut packed = demo_state();
    packed.settings.layout = DesktopLayout::HorizontalTable;
    compact(&mut packed);
    let mut rt = desktop_rt(packed);

    assert_eq!(rect(&spacious_rt, "table-header")[3], 28.0);
    assert_eq!(rect(&rt, "table-header")[3], 24.0);
    let row_gap = rect(&spacious_rt, "table-row-m-1")[3] - rect(&rt, "table-row-m-1")[3];
    assert!(row_gap >= 4.0, "table rows tighten, saved {row_gap}");
    assert_eq!(element(&rt, "table-unread-dot-m-1").radius, 1.0);
    assert_eq!(element(&rt, "table-row-m-1").fill, Color::TRANSPARENT);
    assert!(rect(&rt, "table-pane")[0] >= 227.0);
    assert!(rect(&rt, "table-pane")[2] > 1000.0);

    click(&mut rt, "table-row-m-2");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SelectMessage(MessageId::new("m-2"))]);
    type_into(&mut rt, "table-search", "Invoice");
    assert_eq!(rt.state.search_query, "Invoice");
    assert!(live(&rt, "table-row-m-2"));
    assert!(!live(&rt, "table-row-m-1"));
    click(&mut rt, "filter-tab-全部");
    click(&mut rt, "table-layout-three-pane");
    assert_eq!(rt.state.settings.layout, DesktopLayout::ThreePane);
    assert!(rt.state.drain_effects().contains(&UiEffect::SaveSettings));
    assert!(live(&rt, "list-pane"));
}

#[test]
fn compact_mobile_inbox_tightens_rows_and_keeps_touch_interactions() {
    let spacious_rt = mobile_rt(demo_state());
    let mut packed = demo_state();
    compact(&mut packed);
    let mut rt = mobile_rt(packed);

    let row_gap = rect(&spacious_rt, "mobile-row-m-1")[3] - rect(&rt, "mobile-row-m-1")[3];
    assert!(row_gap >= 10.0, "mobile rows tighten and drop snippet, saved {row_gap}");
    assert!(live(&spacious_rt, "mobile-snippet-m-1"));
    assert!(!live(&rt, "mobile-snippet-m-1"));
    assert_eq!(element(&spacious_rt, "mobile-unread-dot-m-1").radius, 2.5);
    assert_eq!(element(&rt, "mobile-unread-dot-m-1").radius, 1.0);
    assert!(rect(&rt, "mobile-inbox-topbar")[3] < rect(&spacious_rt, "mobile-inbox-topbar")[3]);

    click(&mut rt, "mobile-row-m-1");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SelectMessage(MessageId::new("m-1"))]);
    click(&mut rt, "filter-tab-未读");
    assert_eq!(rt.state.filter_tab, FilterTab::Unread);
    click(&mut rt, "mobile-menu");
    assert!(rt.state.mobile_drawer_open);
    assert!(live(&rt, "mobile-drawer-overlay"));
    let spacious_drawer_h = {
        let mut s = demo_state();
        s.open_mobile_drawer();
        rect(&mobile_rt(s), "mobile-folder-row-inbox")[3]
    };
    let drawer_h = element(&rt, "mobile-folder-row-inbox").rect[3];
    assert!(drawer_h < spacious_drawer_h);
    assert!(drawer_h >= 40.0, "compact drawer rows keep a touch target: {drawer_h}");
    click(&mut rt, "mobile-folder-row-archive");
    assert_eq!(rt.state.selected_folder.as_ref().map(|f| f.as_str()), Some("archive"));
    assert!(!rt.state.mobile_drawer_open);

    rt.state.open_mobile_drawer();
    refresh(&mut rt);
    click(&mut rt, "mobile-drawer-settings");
    assert!(matches!(rt.state.active_route, hato_ui::Route::Settings(_)));
    rt.state.open_mail();
    rt.state.selected_folder = None;
    rt.state.set_filter_tab(FilterTab::All);
    rt.state.set_search_query("");
    rt.state.swipe_row("m-2");
    refresh(&mut rt);
    assert!(live(&rt, "mobile-swipe-trough-m-2"));
    click(&mut rt, "mobile-swipe-archive-m-2");
    assert!(rt.state.drain_effects().contains(&UiEffect::ArchiveMessage(MessageId::new("m-2"))));
    assert!(!live(&rt, "mobile-swipe-trough-m-2"));
}

#[test]
fn compact_mobile_reader_tightens_inset_and_keeps_actions() {
    let spacious_rt = mobile_rt(state_with_open_message());
    let mut packed = state_with_open_message();
    compact(&mut packed);
    let mut rt = mobile_rt(packed);

    let spacious_inset = rect(&spacious_rt, "mobile-reader-header")[0]
        - rect(&spacious_rt, "mobile-reader")[0];
    let compact_inset =
        rect(&rt, "mobile-reader-header")[0] - rect(&rt, "mobile-reader")[0];
    assert!((spacious_inset - 16.0).abs() < 0.5, "spacious inset {spacious_inset}");
    assert!((compact_inset - 13.0).abs() < 0.5, "compact inset {compact_inset}");
    assert!(rect(&rt, "mobile-reader-header")[3] < rect(&spacious_rt, "mobile-reader-header")[3]);
    assert_eq!(rect(&rt, "mobile-action-reply")[3], 44.0);
    let strip_gap = rect(&spacious_rt, "mobile-history-strip")[3]
        - rect(&rt, "mobile-history-strip")[3];
    assert!(strip_gap >= 3.0, "history strip tightens, saved {strip_gap}");

    click(&mut rt, "mobile-action-star");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::ToggleStar(MessageId::new("m-1"))]);
    click(&mut rt, "mobile-reader-more");
    assert!(rt.state.quotes_expanded);
    click(&mut rt, "mobile-action-reply-all");
    assert!(matches!(rt.state.active_route, hato_ui::Route::Compose(_)));
}
