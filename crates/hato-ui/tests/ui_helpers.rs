use hato_domain::{FilterTab, Tag, ThemeMode};
use hato_ui::icons::{MENU, SEARCH};
use hato_ui::{
    AppState, desktop_icon_button, divider, hover_tooltip, mobile_bare_icon, palette, tag_badge,
    tonal_pane, underline_filter_tab,
};
use rune::{Cx, El, Env, Runtime, col, row};

fn fixture_view(_: &AppState, _: &mut Cx<AppState>) -> El {
    let p = palette(ThemeMode::WashiLight);
    let tag = Tag { id: "t-1".into(), name: "Work".to_owned(), color_hex: "#2f6fed".to_owned() };
    let raw = Tag { id: "t-2".into(), name: "Raw".to_owned(), color_hex: "invalid".to_owned() };
    col()
        .key("root")
        .w_full()
        .h_full()
        .gap(8.0)
        .child(tonal_pane("pane", p.sidebar, &p).size(300.0, 80.0))
        .child(hover_tooltip(
            desktop_icon_button("desktop-btn", &SEARCH, &p),
            "desktop-btn",
            "搜索",
            Some("Ctrl+K"),
        ))
        .child(mobile_bare_icon("mobile-btn", &MENU, &p))
        .child(tag_badge(&tag, &p))
        .child(tag_badge(&raw, &p))
        .child(
            row()
                .key("tabs")
                .gap(4.0)
                .child(underline_filter_tab(FilterTab::All, true, &p))
                .child(
                    underline_filter_tab(FilterTab::Unread, false, &p)
                        .on_press(|s: &mut AppState| s.set_filter_tab(FilterTab::Unread)),
                ),
        )
        .child(row().key("divider-wrap").w_full().h(10.0).child(divider(&p)))
}

#[test]
fn primitives_render_and_respond_in_headless_runtime() {
    let mut rt = Runtime::new(
        AppState::default(),
        fixture_view,
        (900.0, 600.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    for key in [
        "pane",
        "desktop-btn",
        "mobile-btn",
        "tag-badge-t-1",
        "tag-badge-t-2",
        "filter-tab-全部",
        "filter-tab-未读",
        "divider-wrap",
    ] {
        assert!(rt.presented(key).is_some(), "missing rendered key {key}");
    }
    let (tx, ty) = rt.find("filter-tab-未读").expect("tab center");
    rt.pointer_down(tx, ty);
    rt.pointer_up(tx, ty);
    rt.frame(0.016);
    assert_eq!(rt.state.filter_tab, FilterTab::Unread);
    let (bx, by) = rt.find("desktop-btn").expect("button center");
    rt.pointer_move(bx, by);
    rt.frame(0.016);
    assert_eq!(rt.state.hovered_tooltip.as_deref(), Some("desktop-btn"));
}
