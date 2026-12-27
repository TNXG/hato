mod support;

use hato_domain::{FilterTab, MessageId};
use hato_ui::views::mobile::{
    drawer::mobile_drawer_overlay, inbox::mobile_inbox_view, reader::mobile_reader_view,
};
use hato_ui::{AppState, Route, SettingsSection, UiEffect, palette};
use rune::{Cx, El, Env, Runtime, col};
use support::{click, demo_state, element, live, state_with_open_message, type_into};

fn inbox_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    mobile_inbox_view(state, &palette(state.settings.theme))
}

fn reader_stage(state: &AppState, cx: &mut Cx<AppState>) -> El {
    mobile_reader_view(state, &palette(state.settings.theme), cx.env().scale)
}

fn drawer_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    col()
        .key("stage")
        .size(390.0, 844.0)
        .child(mobile_drawer_overlay(state, &palette(state.settings.theme)))
}

#[test]
fn mobile_inbox_clicks_filter_rows_search_menu_and_fab() {
    let mut rt = Runtime::new(demo_state(), inbox_stage, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for key in [
        "mobile-inbox", "mobile-inbox-topbar", "mobile-menu", "mobile-unread-badge",
        "mobile-search", "mobile-inbox-tabs", "mobile-inbox-list", "mobile-row-m-1",
        "mobile-compose-fab",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    click(&mut rt, "filter-tab-未读");
    assert_eq!(rt.state.filter_tab, FilterTab::Unread);
    assert!(live(&rt, "mobile-row-m-1"));
    assert!(!live(&rt, "mobile-row-m-3"));
    let p = palette(rt.state.settings.theme);
    let badge = element(&rt, "mobile-unread-badge");
    assert_eq!(badge.label.as_deref(), Some("2 封未读"));
    assert_eq!(badge.fill, rune::Color::TRANSPARENT);
    assert_eq!(badge.text_color, Some(p.accent));
    let dot = element(&rt, "mobile-unread-dot-m-1");
    assert_eq!(dot.fill, p.unread_dot);
    assert_eq!(dot.radius, 2.5);
    assert!(!live(&rt, "mobile-unread-dot-m-3"), "read rows have no unread dot");
    let snippet = element(&rt, "mobile-snippet-m-1");
    assert_eq!(snippet.text.as_deref(), Some("本周完成了三栏布局、阅读面板与移动端适配。"));
    assert!(snippet.truncate);
    assert_eq!(element(&rt, "mobile-compose-fab").radius, 12.0);
    click(&mut rt, "mobile-row-m-1");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SelectMessage(MessageId::new("m-1"))]);
    assert!(element(&rt, "mobile-row-m-1").rect[2] > 0.0);
    click(&mut rt, "mobile-menu");
    assert!(rt.state.mobile_drawer_open);
    rt.state.close_mobile_drawer();
    support::refresh(&mut rt);
    type_into(&mut rt, "mobile-search", "Invoice");
    assert_eq!(rt.state.search_query, "Invoice");
    assert_eq!(rt.state.search_input.text, "Invoice");
    assert!(live(&rt, "mobile-row-m-2"));
    assert!(!live(&rt, "mobile-row-m-1"));
    click(&mut rt, "mobile-compose-fab");
    assert!(matches!(rt.state.active_route, Route::Compose(_)));
}

#[test]
fn mobile_drawer_overlays_above_reader_when_open() {
    let mut state = state_with_open_message();
    state.open_mobile_drawer();
    let mut rt = Runtime::new(state, hato_ui::view, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "mobile-reader"));
    assert!(live(&rt, "mobile-drawer-overlay"));
    assert!(live(&rt, "mobile-drawer"));
    assert!(live(&rt, "mobile-drawer-scrim"));
    rt.pointer_down(350.0, 422.0);
    rt.pointer_up(350.0, 422.0);
    rt.frame(0.016);
    assert!(!rt.state.mobile_drawer_open);
    assert_eq!(rt.state.active_route, Route::Mail);
    assert!(!live(&rt, "mobile-drawer-overlay"));
    assert!(live(&rt, "mobile-reader"));
    assert!(rt.state.selected_message.is_some());
}

#[test]
fn mobile_inbox_swipe_trough_archives_and_closes() {
    let mut state = demo_state();
    state.swipe_row("m-2");
    let mut rt = Runtime::new(state, inbox_stage, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "mobile-swipe-trough-m-2"));
    assert!(live(&rt, "mobile-swipe-archive-m-2"));
    click(&mut rt, "mobile-swipe-archive-m-2");
    assert!(rt.state.swiped_row.is_none());
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::ArchiveMessage(MessageId::new("m-2"))]);
    assert!(!live(&rt, "mobile-swipe-trough-m-2"));
}

#[test]
fn mobile_drawer_overlay_navigates_folders_accounts_tags_and_settings() {
    let mut state = demo_state();
    state.open_mobile_drawer();
    let mut rt = Runtime::new(state, drawer_stage, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for key in [
        "mobile-drawer-overlay", "mobile-drawer-scrim", "mobile-drawer", "mobile-folder-row-inbox",
        "mobile-account-row-acc-1", "mobile-tag-row-work", "mobile-drawer-settings",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    click(&mut rt, "mobile-folder-row-archive");
    assert_eq!(rt.state.selected_folder.as_ref().map(|f| f.as_str()), Some("archive"));
    assert!(!rt.state.mobile_drawer_open);
    assert!(!live(&rt, "mobile-drawer"));

    let mut state = demo_state();
    state.open_mobile_drawer();
    let mut rt = Runtime::new(state, drawer_stage, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt.pointer_down(350.0, 422.0);
    rt.pointer_up(350.0, 422.0);
    rt.frame(0.016);
    assert!(!rt.state.mobile_drawer_open);

    let mut state = demo_state();
    state.open_mobile_drawer();
    let mut rt = Runtime::new(state, drawer_stage, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "mobile-tag-row-personal");
    assert_eq!(rt.state.selected_tag.as_ref().map(|t| t.as_str()), Some("personal"));
    assert!(!rt.state.mobile_drawer_open);

    let mut state = demo_state();
    state.folders.push(hato_domain::Folder {
        id: "acc-1-inbox".into(),
        account_id: Some("acc-1".into()),
        name: "INBOX".into(),
        kind: hato_domain::FolderKind::Inbox,
        unread_count: 0,
    });
    state.open_mobile_drawer();
    let mut rt = Runtime::new(state, drawer_stage, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "mobile-account-row-acc-1");
    assert_eq!(
        rt.state.selected_folder.as_ref().map(|f| f.as_str()),
        Some("acc-1-inbox")
    );
    assert!(!rt.state.mobile_drawer_open);

    let mut state = demo_state();
    state.open_mobile_drawer();
    let mut rt = Runtime::new(state, drawer_stage, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    click(&mut rt, "mobile-drawer-settings");
    assert_eq!(rt.state.active_route, Route::Settings(SettingsSection::FilterRules));
    assert!(!rt.state.mobile_drawer_open);
}

#[test]
fn mobile_reader_actions_quotes_privacy_and_star() {
    let mut rt = Runtime::new(
        state_with_open_message(),
        reader_stage,
        (390.0, 844.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    for key in [
        "mobile-reader", "mobile-reader-topbar", "mobile-reader-body", "mobile-history-strip",
        "mobile-pgp-badge", "mobile-remote-banner", "mobile-reader-attachments",
        "mobile-reader-action-bar", "mobile-action-reply", "mobile-action-reply-all",
        "mobile-action-forward", "mobile-action-star",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert_eq!(element(&rt, "mobile-reader-back").rect[2], 40.0);
    assert_eq!(element(&rt, "mobile-action-reply").rect[3], 44.0);
    click(&mut rt, "mobile-action-star");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::ToggleStar(MessageId::new("m-1"))]);
    assert!(rt.state.selected_message.as_ref().is_some_and(|d| d.summary.is_starred));
    click(&mut rt, "mobile-reader-more");
    assert!(rt.state.quotes_expanded);
    click(&mut rt, "mobile-action-reply-all");
    let Route::Compose(all) = &rt.state.active_route else { panic!("reply-all route") };
    assert!(all.cc.iter().any(|a| a.address == "legal@example.org"));
    assert!(all.quoted_original.is_some());
}

#[test]
fn mobile_reader_topbar_and_action_bar_mutate_or_close() {
    let mut rt = Runtime::new(
        state_with_open_message(),
        reader_stage,
        (390.0, 844.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    click(&mut rt, "mobile-reader-archive");
    assert!(rt.state.selected_message.is_none());
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::ArchiveMessage(MessageId::new("m-1"))]);

    let mut rt = Runtime::new(
        state_with_open_message(),
        reader_stage,
        (390.0, 844.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    click(&mut rt, "mobile-reader-trash");
    assert!(rt.state.selected_message.is_none());
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::DeleteMessage(MessageId::new("m-1"))]);

    let mut rt = Runtime::new(
        state_with_open_message(),
        reader_stage,
        (390.0, 844.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    click(&mut rt, "mobile-reader-back");
    assert!(rt.state.selected_message.is_none());

    let mut rt = Runtime::new(
        state_with_open_message(),
        reader_stage,
        (390.0, 844.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    click(&mut rt, "mobile-action-forward");
    let Route::Compose(fwd) = &rt.state.active_route else { panic!("forward route") };
    assert!(fwd.subject.starts_with("Fwd: "));
    assert!(fwd.quoted_original.is_some());
}
