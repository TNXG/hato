use hato_domain::{
    Account, AppSettings, ConditionField, ConditionOp, Density, DesktopLayout, Draft,
    EmailAddress, FilterAction, FilterCondition, FilterRule, FilterTab, MatchMode, MessageDetail,
    MessageId, MessageSummary, PgpStatus, ProtocolKind, RuleId, ThreadId, ThemeMode,
};
use hato_ui::{AppState, Route, SettingsSection, UiEffect, palette};

fn draft() -> Draft {
    Draft {
        id: "d-1".to_owned(), account_id: "acc-1".into(), in_reply_to: None,
        to: vec![EmailAddress::new(Some("Aoi"), "aoi@example.org")],
        cc: Vec::new(), bcc: Vec::new(), subject: "Hi".to_owned(),
        body_markdown: "Body".to_owned(), quoted_original: None,
        pgp_encrypt: false, pgp_sign: false, attachments: Vec::new(),
    }
}
fn summary(id: &str, folder: &str, subject: &str, from: &str, read: bool) -> MessageSummary {
    MessageSummary {
        id: MessageId::new(id), thread_id: ThreadId::new(format!("t-{id}")),
        account_id: "acc-1".into(), folder_id: folder.into(),
        from: EmailAddress::new(Some(from), format!("{from}@example.org")),
        to: vec![EmailAddress::new(None, "me@example.org")], cc: Vec::new(),
        subject: subject.to_owned(), snippet: format!("snippet for {subject}"),
        sent_at_epoch: 1_700_000_000, display_time: "10:24".to_owned(),
        size_bytes: 1024, is_read: read, is_starred: false, has_attachments: false,
        thread_count: 1, tags: Vec::new(), pgp: PgpStatus::None,
    }
}
fn detail_of(summary: MessageSummary) -> MessageDetail {
    MessageDetail {
        summary, body_text: "Hello".to_owned(), body_html: None, headers: Vec::new(),
        attachments: Vec::new(), blocked_remote_images: 0,
        quoted_history_count: 0, quoted_preview: None,
    }
}
fn ids(list: Vec<&MessageSummary>) -> Vec<&str> {
    list.into_iter().map(|m| m.id.as_str()).collect()
}
fn rule(id: &str, enabled: bool) -> FilterRule {
    FilterRule {
        id: RuleId::new(id), name: format!("Rule {id}"), enabled, account_scope: None,
        match_mode: MatchMode::All,
        conditions: vec![FilterCondition {
            field: ConditionField::Subject, op: ConditionOp::Contains, value: "invoice".to_owned(),
        }],
        actions: vec![FilterAction::Star],
        apply_on_receive: true, apply_on_sent: false, hit_count: 0,
    }
}

#[test]
fn route_transitions_and_defaults() {
    let mut s = AppState::default();
    assert_eq!(s.active_route, Route::Mail);
    assert!(s.messages.is_empty() && s.selected_message.is_none());
    assert_eq!(s.filter_tab, FilterTab::All);
    assert!(!s.mobile_drawer_open && !s.command_palette_open);
    assert!(s.undo_send.is_none() && s.hovered_tooltip.is_none());
    assert!(s.selected_folder.is_none() && s.selected_tag.is_none());
    assert!(s.rules.is_empty() && s.selected_rule_id.is_none());
    assert!(!s.show_remote_images && !s.quotes_expanded);
    assert!(s.status_notice.is_none() && s.pending_effects.is_empty());
    assert_eq!(s.settings.density, Density::Spacious);
    assert_eq!(s.palette(), palette(ThemeMode::CleanLight));
    s.open_mobile_drawer();
    s.open_compose(draft());
    assert!(matches!(s.active_route, Route::Compose(_)) && !s.mobile_drawer_open);
    assert_eq!(s.close_compose().expect("draft returned").id, "d-1");
    assert_eq!(s.active_route, Route::Mail);
    assert!(s.close_compose().is_none());
    s.open_settings(SettingsSection::FilterRules);
    assert_eq!(s.active_route, Route::Settings(SettingsSection::FilterRules));
    s.open_mail();
    assert_eq!(s.active_route, Route::Mail);
}

#[test]
fn list_selection_overlays_and_unread_count() {
    let mut s = AppState::new();
    s.messages = vec![
        summary("m-1", "inbox", "Hello", "aoi", false),
        summary("m-2", "archive", "Report", "kenji", true),
    ];
    s.set_filter_tab(FilterTab::Starred);
    s.set_search_query("  invoice ");
    assert!(s.has_search_query());
    s.swipe_row("m-7");
    assert_eq!(s.swiped_row.as_ref().map(MessageId::as_str), Some("m-7"));
    s.select_message(detail_of(s.messages[0].clone()));
    s.show_remote_images = true;
    s.quotes_expanded = true;
    assert!(s.selected_message.is_some() && s.swiped_row.is_none());
    assert_eq!(s.unread_count(), 1);
    s.select_message(detail_of(s.messages[1].clone()));
    assert!(!s.show_remote_images && !s.quotes_expanded);
    s.clear_selected_message();
    assert!(s.selected_message.is_none());
    s.open_command_palette();
    s.set_command_palette_query("rule");
    assert!(s.command_palette_open && s.command_palette_query == "rule");
    s.close_command_palette();
    assert!(!s.command_palette_open && s.command_palette_query.is_empty());
    s.set_hovered_tooltip(Some("search"));
    assert_eq!(s.hovered_tooltip.as_deref(), Some("search"));
    s.set_hovered_tooltip(None);
    assert!(s.hovered_tooltip.is_none());
    s.set_theme(ThemeMode::SumiDark);
    assert_eq!(s.palette(), palette(ThemeMode::SumiDark));
}

#[test]
fn folder_tag_tab_and_search_filter_messages() {
    let mut s = AppState::new();
    let mut work = summary("m-1", "inbox", "Invoice #1", "aoi", false);
    work.tags = vec!["work".into()];
    let mut personal = summary("m-2", "archive", "Design review", "kenji", true);
    personal.tags = vec!["personal".into()];
    personal.is_starred = true;
    personal.has_attachments = true;
    let mut signed = summary("m-3", "inbox", "Signed contract", "legal", true);
    signed.tags = vec!["work".into()];
    signed.pgp = PgpStatus::Verified { key_id: "ABCD".to_owned() };
    s.messages = vec![work, personal, signed];
    assert_eq!(ids(s.filtered_messages()), vec!["m-1", "m-2", "m-3"]);
    s.select_message(detail_of(s.messages[0].clone()));
    s.select_folder("inbox");
    assert_eq!(s.selected_folder.as_ref().map(|f| f.as_str()), Some("inbox"));
    assert!(s.selected_tag.is_none() && s.selected_message.is_none());
    assert_eq!(ids(s.filtered_messages()), vec!["m-1", "m-3"]);
    s.select_tag("work");
    assert!(s.selected_folder.is_none());
    assert_eq!(ids(s.filtered_messages()), vec!["m-1", "m-3"]);
    s.set_filter_tab(FilterTab::Unread);
    assert_eq!(ids(s.filtered_messages()), vec!["m-1"]);
    s.set_filter_tab(FilterTab::Starred);
    assert!(s.filtered_messages().is_empty());
    s.select_tag("personal");
    assert_eq!(ids(s.filtered_messages()), vec!["m-2"]);
    s.set_filter_tab(FilterTab::Attachments);
    assert_eq!(ids(s.filtered_messages()), vec!["m-2"]);
    s.select_tag("work");
    s.set_filter_tab(FilterTab::Signed);
    assert_eq!(ids(s.filtered_messages()), vec!["m-3"]);
    s.set_filter_tab(FilterTab::All);
    s.select_folder("inbox");
    s.set_search_query("  INVOICE ");
    assert_eq!(ids(s.filtered_messages()), vec!["m-1"]);
    s.set_search_query("legal@example.org");
    assert_eq!(ids(s.filtered_messages()), vec!["m-3"]);
    s.set_search_query("snippet for design");
    s.select_tag("personal");
    assert_eq!(ids(s.filtered_messages()), vec!["m-2"]);
}

#[test]
fn rule_toggle_and_effect_drain() {
    let mut s = AppState::new();
    s.rules = vec![rule("r-1", true), rule("r-2", false)];
    s.select_rule("r-1");
    assert_eq!(s.selected_rule_id.as_ref().map(RuleId::as_str), Some("r-1"));
    let toggled = s.toggle_rule_enabled(&RuleId::new("r-1")).expect("rule found");
    assert!(!toggled && !s.rules[0].enabled);
    let effects = s.drain_effects();
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0], UiEffect::SaveRule(s.rules[0].clone()));
    assert!(s.toggle_rule_enabled(&RuleId::new("missing")).is_none());
    assert!(s.pending_effects.is_empty());
    s.queue_effect(UiEffect::ToggleRead(MessageId::new("m-1")));
    s.queue_effect(UiEffect::RunRulesNow);
    assert_eq!(
        s.drain_effects(),
        vec![
            UiEffect::ToggleRead(MessageId::new("m-1")),
            UiEffect::RunRulesNow
        ]
    );
    assert!(s.drain_effects().is_empty());
}

#[test]
fn open_reply_for_selected_builds_reply_and_reply_all() {
    let mut s = AppState::new();
    s.accounts = vec![Account {
        id: "acc-1".into(), display_name: "Me".to_owned(), email: "me@example.org".to_owned(),
        protocol: ProtocolKind::LocalOnly, signature: String::new(), server: None,
    }];
    s.open_reply_for_selected(false, "> Hello".to_owned());
    assert_eq!(s.active_route, Route::Mail);
    assert!(s.status_notice.is_some());

    let mut base = summary("m-1", "inbox", "Hello", "aoi", false);
    base.to = vec![
        EmailAddress::new(None, "me@example.org"),
        EmailAddress::new(Some("Kenji"), "kenji@example.org"),
    ];
    base.cc = vec![
        EmailAddress::new(None, "me@example.org"),
        EmailAddress::new(Some("Legal"), "legal@example.org"),
    ];
    s.select_message(detail_of(base.clone()));
    s.open_reply_for_selected(false, "> Hello".to_owned());
    let Route::Compose(reply) = &s.active_route else { panic!("compose route expected") };
    assert_eq!(reply.to.len(), 1);
    assert_eq!(reply.to[0].address, "aoi@example.org");
    assert!(reply.cc.is_empty());
    assert_eq!(reply.subject, "Re: Hello");
    assert_eq!(reply.quoted_original.as_deref(), Some("> Hello"));
    assert_eq!(reply.in_reply_to.as_ref().map(MessageId::as_str), Some("m-1"));
    assert_eq!(reply.id, "draft-m-1");
    assert!(s.status_notice.is_none());

    s.open_mail();
    let mut already = base;
    already.subject = "Re: Hello".to_owned();
    already.pgp = PgpStatus::Encrypted;
    s.select_message(detail_of(already));
    s.open_reply_for_selected(true, "   ".to_owned());
    let Route::Compose(all) = &s.active_route else { panic!("compose route expected") };
    assert_eq!(all.to.iter().map(|a| a.address.as_str()).collect::<Vec<_>>(), vec!["aoi@example.org", "kenji@example.org"]);
    assert_eq!(all.cc.iter().map(|a| a.address.as_str()).collect::<Vec<_>>(), vec!["legal@example.org"]);
    assert_eq!(all.subject, "Re: Hello");
    assert!(all.quoted_original.is_none());
    assert!(all.pgp_encrypt && !all.pgp_sign);
}

#[test]
fn undo_send_lifecycle_uses_configured_delay() {
    let mut s = AppState::with_settings(AppSettings { undo_send_secs: 2, ..Default::default() });
    s.open_compose(draft());
    s.queue_undo_send(draft());
    assert_eq!(s.active_route, Route::Mail);
    assert_eq!(s.undo_send.as_ref().map(|t| t.seconds_left), Some(2));
    assert!(s.tick_undo_send().is_none());
    assert_eq!(s.undo_send.as_ref().map(|t| t.seconds_left), Some(1));
    assert_eq!(s.tick_undo_send().expect("draft sent at zero").id, "d-1");
    assert!(s.undo_send.is_none());
    s.queue_undo_send(draft());
    assert_eq!(s.cancel_undo_send().expect("draft cancelled").id, "d-1");
    assert!(s.cancel_undo_send().is_none());
}

#[test]
fn theme_layout_sidebar_and_mobile_breakpoint() {
    let mut s = AppState::new();
    assert_eq!(s.toggle_theme(), ThemeMode::SumiDark);
    assert_eq!(s.settings.theme, ThemeMode::SumiDark);
    assert_eq!(s.toggle_theme(), ThemeMode::CleanLight);
    assert_eq!(s.toggle_layout(), DesktopLayout::HorizontalTable);
    assert!(s.toggle_sidebar() && s.settings.sidebar_collapsed);
    assert!(AppState::is_mobile_width(390.0));
    assert!(!AppState::is_mobile_width(720.0));
    assert!(!AppState::is_mobile_width(1280.0));
    s.toggle_mobile_drawer();
    assert!(s.mobile_drawer_open);
    s.close_mobile_drawer();
    assert!(!s.mobile_drawer_open);
}

#[test]
fn quick_theme_toggle_remembers_last_light_scheme() {
    let mut s = AppState::new();
    assert_eq!(s.toggle_theme(), ThemeMode::SumiDark);
    assert_eq!(s.toggle_theme(), ThemeMode::CleanLight);

    for light in [ThemeMode::GraphiteSeal, ThemeMode::WashiLight] {
        s.set_theme(light);
        assert_eq!(s.settings.theme, light);
        assert_eq!(s.toggle_theme(), ThemeMode::SumiDark);
        assert_eq!(s.settings.theme, ThemeMode::SumiDark);
        assert_eq!(s.toggle_theme(), light);
        assert_eq!(s.settings.theme, light);
    }

    let mut loaded = AppState::with_settings(AppSettings {
        theme: ThemeMode::WashiLight,
        ..AppSettings::default()
    });
    assert_eq!(loaded.toggle_theme(), ThemeMode::SumiDark);
    assert_eq!(loaded.toggle_theme(), ThemeMode::WashiLight);

    let mut dark_loaded = AppState::with_settings(AppSettings {
        theme: ThemeMode::SumiDark,
        ..AppSettings::default()
    });
    assert_eq!(dark_loaded.toggle_theme(), ThemeMode::CleanLight);
    assert_eq!(dark_loaded.toggle_theme(), ThemeMode::SumiDark);
    assert_eq!(dark_loaded.toggle_theme(), ThemeMode::CleanLight);

    let mut hydrated = AppState::new();
    hydrated.settings.theme = ThemeMode::GraphiteSeal;
    assert_eq!(hydrated.toggle_theme(), ThemeMode::SumiDark);
    assert_eq!(hydrated.toggle_theme(), ThemeMode::GraphiteSeal);
    assert!(s.pending_effects.is_empty());
}
