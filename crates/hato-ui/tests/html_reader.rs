use hato_domain::{EmailAddress, MessageDetail, MessageSummary};
use hato_ui::views::{desktop::reader::reader_view, mobile::reader::mobile_reader_view};
use hato_ui::{AppState, palette};
use rune::{Cursor, Cx, El, Env, Key, KeyEvent, Mods, Runtime};

fn detail_for(id: &str) -> MessageDetail {
    MessageDetail {
        summary: MessageSummary {
            id: id.into(),
            thread_id: id.into(),
            account_id: "local".into(),
            folder_id: "inbox".into(),
            from: EmailAddress::new(None, "sender@example.org"),
            to: vec![],
            cc: vec![],
            subject: "HTML reader fixture".to_owned(),
            snippet: "List preview".to_owned(),
            sent_at_epoch: 0,
            display_time: String::new(),
            size_bytes: 0,
            is_read: true,
            is_starred: false,
            has_attachments: false,
            thread_count: 1,
            tags: vec![],
            pgp: Default::default(),
        },
        body_text: String::new(),
        body_html: None,
        headers: vec![],
        attachments: vec![],
        blocked_remote_images: 0,
        quoted_history_count: 0,
        quoted_preview: None,
    }
}

fn desktop(state: &AppState, cx: &mut Cx<AppState>) -> El {
    reader_view(state, &palette(state.settings.theme), cx.env().scale)
}

fn mobile(state: &AppState, cx: &mut Cx<AppState>) -> El {
    mobile_reader_view(state, &palette(state.settings.theme), cx.env().scale)
}

fn for_each_reader(detail: &MessageDetail, mut check: impl FnMut(&mut Runtime<AppState>, bool)) {
    for (view, size, narrow) in [
        (
            desktop as fn(&AppState, &mut Cx<AppState>) -> El,
            (900.0, 800.0),
            false,
        ),
        (mobile, (375.0, 844.0), true),
    ] {
        let mut state = AppState::default();
        state.select_message(detail.clone());
        let mut rt = Runtime::new(
            state,
            view,
            size,
            Env::new(false, if narrow { 2.0 } else { 1.0 }),
        );
        for _ in 0..4 {
            rt.frame(0.016);
        }
        check(&mut rt, narrow);
    }
}

fn has_text(rt: &Runtime<AppState>, value: &str) -> bool {
    rt.elements()
        .iter()
        .any(|el| !el.exiting && el.text.as_deref() == Some(value))
}

#[test]
fn css_layout_uses_the_pane_width_and_draws_clickable_links() {
    let mut detail = detail_for("m-1");
    detail.body_text = "Plain alternative".to_owned();
    detail.body_html = Some(concat!(
        "<style>body { margin:0 } .wide {height:80px} ",
        "@media (max-width: 500px) { .wide {height:180px} }</style>",
        "<table cellspacing=0 cellpadding=0 style='width:100%;table-layout:fixed'><tr>",
        "<td><a style='display:block' href='https://example.org/status'>Status</a></td>",
        "<td><a style='display:block' href='file:///not-an-email-link'>Local path</a></td></tr></table>",
        "<div class=wide>Responsive section</div>",
    ).to_owned());
    for_each_reader(&detail, |rt, narrow| {
        assert!(!has_text(rt, "Plain alternative"));
        let ([x, y, w, h], _) = rt
            .presented("mail-html-paint-0")
            .expect("painted email body");
        assert!(
            if narrow {
                h > 180.0
            } else {
                (80.0..150.0).contains(&h)
            },
            "height {h}"
        );
        for (fraction, expected) in [(0.25, vec!["https://example.org/status"]), (0.75, vec![])] {
            rt.pointer_down(x + w * fraction, y + 8.0);
            rt.pointer_up(x + w * fraction, y + 8.0);
            rt.frame(0.016);
            assert_eq!(rt.take_url_requests(), expected);
        }
    });
}

#[test]
fn scrolls_to_a_link_after_the_first_paint_strip() {
    let mut detail = detail_for("m-1");
    detail.body_html = Some(
        concat!(
            "<div style='height:1200px;background:#fafafa'>Long email</div>",
            "<a href='https://example.org/end'>Read more</a>",
        )
        .to_owned(),
    );
    for_each_reader(&detail, |rt, narrow| {
        let last = if narrow {
            "mail-html-paint-2"
        } else {
            "mail-html-paint-1"
        };
        let ([x, y, _, _], _) = rt.presented("mail-html-paint-0").expect("first strip");
        let ([_, below, _, _], _) = rt.presented(last).expect("last strip");
        assert!(below > y + 900.0);
        rt.wheel(x + 20.0, y + 20.0, -1200.0);
        for _ in 0..40 {
            rt.frame(0.016);
        }
        let ([x, y, _, _], _) = rt.presented(last).expect("scrolled strip");
        assert!(y + 186.0 < 800.0);
        rt.pointer_down(x + 16.0, y + 186.0);
        rt.pointer_up(x + 16.0, y + 186.0);
        rt.frame(0.016);
        assert_eq!(rt.take_url_requests(), ["https://example.org/end"]);
    });
}

#[test]
fn quote_only_html_does_not_reveal_the_plain_quote_when_collapsed() {
    let mut detail = detail_for("m-1");
    detail.body_html =
        Some("<blockquote style='display:block!important'>Quoted secret</blockquote>".to_owned());
    detail.body_text = "Quoted secret".to_owned();
    detail.quoted_history_count = 1;
    detail.quoted_preview = Some("Quote preview".to_owned());
    for_each_reader(&detail, |rt, narrow| {
        assert!(!has_text(rt, "Quoted secret"));
        assert!(rt.presented("mail-html-paint-0").is_none());
        let key = if narrow {
            "mobile-history-strip"
        } else {
            "reader-quotes-toggle"
        };
        let (x, y) = rt.find(key).expect("quote toggle");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        assert!(rt.presented("mail-html-paint-0").is_some());
    });
}

#[test]
fn dragging_selects_and_copies_only_the_html_text_range() {
    let mut detail = detail_for("m-1");
    detail.body_html = Some(
        concat!(
            "<style>.tail:hover {color:#a00000}</style>",
            "<div style='font: 20px/26px sans-serif'>中文正文と日本語</div>",
            "<div class=tail>Not part of the selection.</div>",
        )
        .to_owned(),
    );
    detail.body_text = "Different plain alternative".to_owned();
    for_each_reader(&detail, |rt, _| {
        let ([x, y, _, _], _) = rt.presented("mail-html-paint-0").expect("painted body");
        rt.pointer_down(x + 1.0, y + 10.0);
        rt.pointer_move(x + 90.0, y + 35.0);
        rt.frame(0.016);
        rt.pointer_move(x + 210.0, y + 10.0);
        rt.pointer_up(x + 210.0, y + 10.0);
        rt.frame(0.016);
        rt.pointer_move(x + 25.0, y + 35.0);
        rt.frame(0.016);
        rt.key(KeyEvent {
            key: Key::Command('c'),
            mods: Mods::CMD,
        });
        rt.frame(0.016);
        assert_eq!(rt.take_copy_request().as_deref(), Some("中文正文と日本語"));

        rt.secondary_down(x + 30.0, y + 12.0);
        rt.secondary_up(x + 30.0, y + 12.0);
        rt.frame(0.016);
        rt.resolve_popup(Some("copy")).expect("copy context menu");
        rt.frame(0.016);
        assert_eq!(rt.take_copy_request().as_deref(), Some("中文正文と日本語"));
    });
}

#[test]
fn dragging_link_text_selects_without_opening_the_link() {
    let mut detail = detail_for("m-7");
    detail.body_html = Some(
        concat!(
            "<a style='display:block;font:20px monospace' href='https://example.org/link'>",
            "Selectable link text</a>",
        )
        .to_owned(),
    );
    for_each_reader(&detail, |rt, _| {
        let ([x, y, _, _], _) = rt.presented("mail-html-paint-0").expect("painted body");
        rt.pointer_down(x + 1.0, y + 10.0);
        rt.pointer_move(x + 245.0, y + 10.0);
        rt.frame(0.016);
        rt.pointer_up(x + 245.0, y + 10.0);
        rt.frame(0.016);
        assert!(rt.take_url_requests().is_empty());
        rt.key(KeyEvent {
            key: Key::Command('c'),
            mods: Mods::CMD,
        });
        rt.frame(0.016);
        assert_eq!(
            rt.take_copy_request().as_deref(),
            Some("Selectable link text")
        );
    });
}

#[test]
fn pointer_uses_the_hovered_dom_element_and_clears_hover_on_leave() {
    let mut detail = detail_for("m-1");
    detail.body_html = Some(
        concat!(
            "<style>.card .hovered {display:none} .card:hover .hovered {display:block} ",
            ".card:hover .idle {display:none} a {display:block;cursor:pointer}</style>",
            "<div class=card style='height:56px'>",
            "<a class=idle href='https://example.org/idle'>Idle link</a>",
            "<a class=hovered href='https://example.org/hovered'>Hovered link</a>",
            "</div><div>Ordinary text</div>",
        )
        .to_owned(),
    );
    for_each_reader(&detail, |rt, _| {
        let ([x, y, _, _], _) = rt.presented("mail-html-paint-0").expect("painted body");
        rt.pointer_move(x + 7.0, y + 8.0);
        rt.frame(0.016);
        assert_eq!(rt.cursor(), Cursor::Pointer);
        rt.pointer_down(x + 7.0, y + 8.0);
        rt.pointer_up(x + 7.0, y + 8.0);
        rt.frame(0.016);
        assert_eq!(rt.take_url_requests(), ["https://example.org/hovered"]);

        rt.pointer_move(x + 7.0, y + 64.0);
        rt.frame(0.016);
        assert_eq!(rt.cursor(), Cursor::Text);
        rt.pointer_leave();
        rt.frame(0.016);
        assert_eq!(rt.cursor(), Cursor::Default);
    });
}

#[test]
fn plain_fallback_hides_quoted_lines_until_expanded() {
    let mut detail = detail_for("m-4");
    detail.body_html = Some(" ".repeat(1024 * 1024 + 1) + "<p>Too large</p>");
    detail.body_text = "Current reply\n\n> Old message\n> Another quoted line".to_owned();
    detail.quoted_history_count = 2;
    detail.quoted_preview = Some("Old message Another quoted line".to_owned());
    for_each_reader(&detail, |rt, narrow| {
        assert!(has_text(rt, "Current reply"));
        assert!(!has_text(rt, "> Old message\n> Another quoted line"));
        let key = if narrow {
            "mobile-history-strip"
        } else {
            "reader-quotes-toggle"
        };
        let (x, y) = rt.find(key).expect("quote toggle");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        assert!(has_text(rt, "> Old message\n> Another quoted line"));
    });
}

#[test]
fn raster_limit_fallback_does_not_show_unmarked_html_quotes() {
    let mut detail = detail_for("m-5");
    detail.body_html = Some(
        concat!(
            "<div style='height:40000px'>Current reply</div>",
            "<blockquote>Unmarked quote</blockquote>",
        )
        .to_owned(),
    );
    detail.body_text = "Current reply Unmarked quote".to_owned();
    detail.quoted_history_count = 1;
    detail.quoted_preview = Some("Unmarked quote".to_owned());
    for_each_reader(&detail, |rt, _| {
        assert!(rt.presented("mail-html-paint-0").is_none());
        assert!(has_text(rt, "Current reply"));
        assert!(!has_text(rt, "Current reply Unmarked quote"));
    });
}

#[test]
fn html_body_and_allowed_links_are_accessible_to_keyboard_and_assistive_tech() {
    use rune::a11y::{Action, Role};

    let mut detail = detail_for("m-6");
    detail.body_html = Some(
        concat!(
            "<p>Accessible message</p><p hidden>Hidden sentence</p>",
            "<a href='https://example.org/first'>First link</a><br>",
            "<a href='file:///local'>Local file</a><br>",
            "<a href='mailto:test@example.org'>Email sender</a>",
        )
        .to_owned(),
    );
    for_each_reader(&detail, |rt, _| {
        let tree = rt.accessibility_tree();
        let names: Vec<_> = tree
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label())
            .collect();
        assert!(names.iter().any(|name| name.contains("Accessible message")));
        assert!(!names.iter().any(|name| name.contains("Hidden sentence")));
        let links: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::Link)
            .filter_map(|(_, node)| node.label())
            .collect();
        assert_eq!(links, ["First link", "Email sender"]);

        rt.set_full_keyboard_access(true);
        rt.update(|_, tx| tx.focus("mail-html-document", true));
        rt.frame(0.016);
        rt.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.take_url_requests(), ["https://example.org/first"]);
        rt.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        let key = rt
            .presented_focus_key()
            .expect("second HTML link has keyboard focus")
            .to_owned();
        assert!(rt.accessibility_action(&key, Action::Click, None));
        rt.frame(0.016);
        assert_eq!(rt.take_url_requests(), ["mailto:test@example.org"]);
    });
}

#[test]
fn empty_html_falls_back_and_switching_messages_replaces_the_body() {
    let mut detail = detail_for("m-3");
    detail.body_html = Some("<style>Hidden style</style><p> </p>".to_owned());
    detail.body_text = "Readable alternative".to_owned();
    for_each_reader(&detail, |rt, _| {
        assert!(has_text(rt, "Readable alternative"));
        let mut next = detail_for("m-2");
        next.body_html = Some("<p>Only the HTML part</p>".to_owned());
        next.body_text.clear();
        rt.state.select_message(next);
        rt.invalidate();
        for _ in 0..4 {
            rt.frame(0.016);
        }
        assert!(rt.presented("mail-html-paint-0").is_some());
        assert!(!has_text(rt, "Readable alternative"));
    });
}
