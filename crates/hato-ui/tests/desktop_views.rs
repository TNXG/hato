mod support;

use hato_domain::{
    Account, AccountId, DesktopLayout, FilterTab, Folder, FolderKind, MessageId, ProtocolKind,
};
use hato_ui::views::desktop::{
    list::list_view, reader::reader_view, sidebar::sidebar_view, table::table_view,
};
use hato_ui::{AppState, Route, UiEffect, palette};
use rune::{Cx, El, Env, Runtime, row};
use support::{
    click, demo_state, detail_for, element, live, rect, refresh, state_with_open_message,
    type_into,
};

fn sidebar_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    row()
        .key("sidebar-stage")
        .size(400.0, 800.0)
        .child(sidebar_view(state, &palette(state.settings.theme)))
}

fn list_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    row()
        .key("list-stage")
        .size(500.0, 800.0)
        .child(list_view(state, &palette(state.settings.theme)))
}

fn table_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    table_view(state, &palette(state.settings.theme))
}

fn reader_stage(state: &AppState, _: &mut Cx<AppState>) -> El {
    reader_view(state, &palette(state.settings.theme))
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..40 {
        rt.frame(0.016);
    }
}

#[test]
fn sidebar_view_is_a_pure_navigation_tree_and_omits_moved_titlebar_buttons() {
    let mut rt = Runtime::new(demo_state(), sidebar_stage, (400.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    let p = palette(rt.state.settings.theme);
    assert_eq!(rect(&rt, "sidebar-expanded")[2], 228.0);
    assert!(live(&rt, "sidebar-unified-inbox"));
    assert!(live(&rt, "sidebar-tag-work"));
    assert_eq!(element(&rt, "sidebar-unified-inbox").fill, p.selected);
    assert_eq!(element(&rt, "sidebar-unified-inbox-count").text_color, Some(p.accent));
    assert_eq!(element(&rt, "sidebar-drafts-count").text_color, Some(p.text_muted));
    assert!(!live(&rt, "sidebar-compose"));
    assert!(!live(&rt, "sidebar-collapse"));
    assert!(!live(&rt, "sidebar-settings"));
    click(&mut rt, "sidebar-starred");
    settle(&mut rt);
    assert_eq!(rt.state.selected_folder.as_ref().map(|f| f.as_str()), Some("starred"));
    assert_eq!(element(&rt, "sidebar-starred").fill, p.selected);
    assert_eq!(element(&rt, "sidebar-unified-inbox").fill, rune::Color::TRANSPARENT);
    click(&mut rt, "sidebar-tag-work");
    settle(&mut rt);
    assert_eq!(rt.state.selected_tag.as_ref().map(|t| t.as_str()), Some("work"));
    assert_eq!(element(&rt, "sidebar-tag-work").fill, p.selected);
    rt.state.settings.sidebar_collapsed = true;
    refresh(&mut rt);
    assert_eq!(rect(&rt, "sidebar-collapsed")[2], 52.0);
}

#[test]
fn list_view_filters_selects_and_queues_toolbar_effects() {
    let mut rt = Runtime::new(demo_state(), list_stage, (500.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert_eq!(rect(&rt, "list-pane")[2], 356.0);
    assert!(live(&rt, "list-row-m-1"));
    assert!(live(&rt, "list-row-m-2"));
    click(&mut rt, "filter-tab-星标");
    assert_eq!(rt.state.filter_tab, FilterTab::Starred);
    assert!(!live(&rt, "list-row-m-1"));
    assert!(live(&rt, "list-row-m-2"));
    click(&mut rt, "list-row-m-2");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SelectMessage(MessageId::new("m-2"))]);
    assert!(!live(&rt, "list-refresh"));
    assert!(!live(&rt, "list-layout"));
    type_into(&mut rt, "list-search", "Invoice");
    assert_eq!(rt.state.search_query, "Invoice");
    assert_eq!(rt.state.search_input.text, "Invoice");
    assert!(live(&rt, "list-row-m-2"));
    assert!(!live(&rt, "list-row-m-1"));
}

#[test]
fn list_unread_count_is_accent_text_and_rows_show_dots_snippets_and_selection() {
    let mut rt = Runtime::new(demo_state(), list_stage, (500.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    let p = palette(rt.state.settings.theme);
    let badge = element(&rt, "list-unread-badge");
    assert_eq!(badge.label.as_deref(), Some("2 封未读"));
    assert_eq!(badge.fill, rune::Color::TRANSPARENT);
    assert_eq!(badge.text_color, Some(p.accent));
    let dot = element(&rt, "list-unread-dot-m-1");
    assert_eq!(dot.fill, p.unread_dot);
    assert_eq!(dot.radius, 2.5);
    assert!(!live(&rt, "list-unread-dot-m-3"), "read rows have no unread dot");
    let snippet = element(&rt, "list-snippet-m-1");
    assert_eq!(snippet.text.as_deref(), Some("本周完成了三栏布局、阅读面板与移动端适配。"));
    assert!(snippet.truncate);
    assert!(!snippet.text_cut);
    assert_eq!(element(&rt, "list-row-m-1").fill, rune::Color::TRANSPARENT);
    assert_eq!(element(&rt, "list-row-bar-m-1").fill, rune::Color::TRANSPARENT);

    rt.state.select_message(detail_for("m-1"));
    refresh(&mut rt);
    settle(&mut rt);
    assert_eq!(element(&rt, "list-row-m-1").fill, p.selected);
    assert_eq!(element(&rt, "list-row-bar-m-1").fill, p.accent);
    assert_eq!(element(&rt, "list-row-m-2").fill, rune::Color::TRANSPARENT);
    assert_eq!(element(&rt, "list-row-bar-m-2").fill, rune::Color::TRANSPARENT);
}

#[test]
fn table_view_filters_rows_and_switches_layout() {
    let mut rt = Runtime::new(demo_state(), table_stage, (1000.0, 600.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert_eq!(rect(&rt, "table-pane")[2], 1000.0);
    assert!(live(&rt, "table-header"));
    assert!(live(&rt, "table-row-m-1"));
    click(&mut rt, "filter-tab-已签名");
    assert_eq!(rt.state.filter_tab, FilterTab::Signed);
    assert!(live(&rt, "table-row-m-1"));
    assert!(!live(&rt, "table-row-m-3"));
    click(&mut rt, "table-row-m-1");
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SelectMessage(MessageId::new("m-1"))]);
    assert_eq!(rect(&rt, "table-header-attach")[2], 46.0);
    assert!(element(&rt, "table-header-attach").label.is_none());
    assert!(live(&rt, "table-vim-status-bar"));
    let p = palette(rt.state.settings.theme);
    let dot = element(&rt, "table-unread-dot-m-1");
    assert_eq!(dot.fill, p.unread_dot);
    assert_eq!(dot.radius, 2.5);
    assert!(!live(&rt, "table-unread-dot-m-3"));
    rt.state.select_message(detail_for("m-1"));
    refresh(&mut rt);
    settle(&mut rt);
    assert_eq!(element(&rt, "table-row-m-1").fill, p.selected);
    assert_eq!(element(&rt, "table-row-bar-m-1").fill, p.accent);
    click(&mut rt, "table-layout-horizontal-table");
    assert_eq!(rt.state.settings.layout, DesktopLayout::HorizontalTable);
    assert!(rt.state.drain_effects().contains(&UiEffect::SaveSettings));
    click(&mut rt, "table-layout-three-pane");
    assert_eq!(rt.state.settings.layout, DesktopLayout::ThreePane);
    click(&mut rt, "filter-tab-全部");
    type_into(&mut rt, "table-search", "Invoice");
    assert_eq!(rt.state.search_query, "Invoice");
    assert!(live(&rt, "table-row-m-2"));
    assert!(!live(&rt, "table-row-m-1"));
}

#[test]
fn reader_view_quotes_privacy_and_toolbar_actions() {
    let mut rt = Runtime::new(
        state_with_open_message(),
        reader_stage,
        (900.0, 1200.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    for key in [
        "reader-pane", "reader-toolbar", "reader-header", "reader-subject-row", "reader-pgp",
        "reader-privacy-banner", "reader-content", "reader-quotes", "reader-attachments",
        "reader-attachment-att-1",
    ] {
        assert!(live(&rt, key), "missing {key}");
    }
    assert_eq!(element(&rt, "reader-reply").label.as_deref(), Some("回复"));
    assert_eq!(element(&rt, "reader-reply-all").label.as_deref(), Some("全部回复"));
    assert_eq!(element(&rt, "reader-forward").label.as_deref(), Some("转发"));
    assert_eq!(element(&rt, "reader-pgp").label.as_deref(), Some("PGP 签名已验证"));
    assert_eq!(element(&rt, "reader-avatar").radius, 18.0);
    assert_eq!(rect(&rt, "reader-avatar")[2], 36.0);
    click(&mut rt, "reader-quotes-toggle");
    assert!(rt.state.quotes_expanded);
    assert!(live(&rt, "reader-quotes-body"));
    click(&mut rt, "reader-quotes-toggle");
    assert!(!rt.state.quotes_expanded);
    assert!(!live(&rt, "reader-quotes-body"));
    click(&mut rt, "reader-show-images");
    assert!(rt.state.show_remote_images);
    assert!(!live(&rt, "reader-privacy-banner"));
    click(&mut rt, "reader-star");
    click(&mut rt, "reader-archive");
    click(&mut rt, "reader-trash");
    let effects = rt.state.drain_effects();
    assert!(effects.contains(&UiEffect::ToggleStar(MessageId::new("m-1"))));
    assert!(effects.contains(&UiEffect::ArchiveMessage(MessageId::new("m-1"))));
    assert!(effects.contains(&UiEffect::DeleteMessage(MessageId::new("m-1"))));
    click(&mut rt, "reader-reply");
    assert!(matches!(rt.state.active_route, Route::Compose(_)));
    let Route::Compose(reply) = &rt.state.active_route else { panic!("reply route") };
    assert_eq!(reply.in_reply_to.as_ref().map(|id| id.as_str()), Some("m-1"));
    rt.state.open_mail();
    refresh(&mut rt);
    click(&mut rt, "reader-reply-all");
    let Route::Compose(all) = &rt.state.active_route else { panic!("reply-all route") };
    assert!(all.cc.iter().any(|a| a.address == "legal@example.org"));
    rt.state.open_mail();
    refresh(&mut rt);
    click(&mut rt, "reader-forward");
    let Route::Compose(fwd) = &rt.state.active_route else { panic!("forward route") };
    assert!(fwd.subject.starts_with("Fwd: "));
    assert!(fwd.quoted_original.is_some());
}

#[test]
fn sidebar_renders_collapsible_multi_account_tree_and_local_folders() {
    let mut state = demo_state();
    state.accounts.push(Account {
        id: AccountId::new("acc-2"),
        display_name: "Kenji Sato".to_owned(),
        email: "kenji@example.org".to_owned(),
        protocol: ProtocolKind::ImapSmtp,
        signature: String::new(),
        server: None,
    });
    state.folders.push(Folder {
        id: "local-notes".into(),
        account_id: None,
        name: "本地笔记".to_owned(),
        kind: FolderKind::Custom,
        unread_count: 0,
    });
    state.folders.push(Folder {
        id: "acc2-inbox".into(),
        account_id: Some("acc-2".into()),
        name: "Kenji 收件箱".to_owned(),
        kind: FolderKind::Inbox,
        unread_count: 1,
    });
    let mut rt = Runtime::new(state, sidebar_stage, (400.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "sidebar-accounts-label"));
    assert!(live(&rt, "sidebar-local-folders-label"));
    assert!(live(&rt, "sidebar-account-acc-1"));
    assert!(live(&rt, "sidebar-account-acc-2"));
    assert!(live(&rt, "sidebar-account-folder-work-projects"));
    assert!(live(&rt, "sidebar-account-folder-acc2-inbox"));
    assert!(live(&rt, "sidebar-local-folder-local-notes"));
    click(&mut rt, "sidebar-account-acc-1");
    assert!(rt.state.is_account_collapsed(&AccountId::new("acc-1")));
    assert!(!live(&rt, "sidebar-account-folder-work-projects"));
    click(&mut rt, "sidebar-account-acc-1");
    assert!(live(&rt, "sidebar-account-folder-work-projects"));
    click(&mut rt, "sidebar-local-folder-local-notes");
    assert_eq!(rt.state.selected_folder.as_ref().map(|f| f.as_str()), Some("local-notes"));
}

#[test]
fn reader_view_shows_quiet_empty_state_without_selection() {
    let rt = Runtime::new(demo_state(), reader_stage, (800.0, 600.0), Env::new(false, 1.0));
    let mut rt = rt;
    rt.frame(0.0);
    assert!(live(&rt, "reader-pane"));
    assert!(!live(&rt, "reader-toolbar"));
    let mut state = demo_state();
    state.select_message(detail_for("m-3"));
    let mut rt = Runtime::new(state, reader_stage, (800.0, 600.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(live(&rt, "reader-attachment-att-1"));
}
