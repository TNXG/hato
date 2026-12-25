use std::collections::HashSet;

use hato_ui::hato_brand_mark;
use hato_ui::AppState;
use hato_ui::icons::{
    ARCHIVE, ARROW_LEFT, CHECK, CHEVRON_DOWN, CHEVRON_RIGHT, COMMAND, DOWNLOAD, EXTERNAL_LINK,
    FILE_TEXT, FILTER, FOLDER, FORWARD, HARD_DRIVE, HATO_MARK, HATO_MARK_LEFT, HATO_MARK_RIGHT,
    IMAGE_OFF, INBOX, LOCK, MAXIMIZE, MENU, MINIMIZE, MOON, MORE, PANEL_LEFT_CLOSE,
    PANEL_LEFT_OPEN, PAPERCLIP, PLUS, REFRESH, REPLY, REPLY_ALL, RESTORE, SEARCH, SEND, SETTINGS,
    SHIELD_CHECK, SLIDERS, SPARKLES, STAR, SUN, TRASH, UNDO, X,
};
use rune::{Cx, El, Env, Icon, Runtime, icon, row};

fn all_icons() -> Vec<(&'static str, &'static Icon)> {
    vec![
        ("PLUS", &PLUS), ("INBOX", &INBOX), ("STAR", &STAR), ("FILE_TEXT", &FILE_TEXT),
        ("SEND", &SEND), ("ARCHIVE", &ARCHIVE), ("TRASH", &TRASH), ("FOLDER", &FOLDER),
        ("SEARCH", &SEARCH), ("SLIDERS", &SLIDERS), ("REFRESH", &REFRESH), ("REPLY", &REPLY),
        ("REPLY_ALL", &REPLY_ALL), ("FORWARD", &FORWARD), ("SHIELD_CHECK", &SHIELD_CHECK),
        ("IMAGE_OFF", &IMAGE_OFF), ("PAPERCLIP", &PAPERCLIP), ("DOWNLOAD", &DOWNLOAD),
        ("EXTERNAL_LINK", &EXTERNAL_LINK), ("MORE", &MORE), ("X", &X),
        ("CHEVRON_DOWN", &CHEVRON_DOWN), ("CHEVRON_RIGHT", &CHEVRON_RIGHT),
        ("PANEL_LEFT_CLOSE", &PANEL_LEFT_CLOSE), ("PANEL_LEFT_OPEN", &PANEL_LEFT_OPEN),
        ("SETTINGS", &SETTINGS), ("MENU", &MENU), ("ARROW_LEFT", &ARROW_LEFT), ("LOCK", &LOCK),
        ("COMMAND", &COMMAND), ("CHECK", &CHECK), ("UNDO", &UNDO), ("HARD_DRIVE", &HARD_DRIVE),
        ("FILTER", &FILTER), ("SPARKLES", &SPARKLES),
        ("MINIMIZE", &MINIMIZE), ("MAXIMIZE", &MAXIMIZE), ("RESTORE", &RESTORE),
        ("SUN", &SUN), ("MOON", &MOON),
    ]
}

#[test]
fn every_required_glyph_is_a_unique_lucide_style_icon() {
    let icons = all_icons();
    assert_eq!(icons.len(), 40);
    let mut constant_names = HashSet::new();
    let mut icon_names = HashSet::new();
    for (constant, icon) in &icons {
        assert!(constant_names.insert(*constant), "duplicate constant {constant}");
        assert!(icon_names.insert(icon.name), "duplicate icon id {}", icon.name);
        assert!(!icon.name.is_empty(), "{constant} has empty name");
        assert_eq!(icon.view, 24.0, "{constant} must use a 24pt viewBox");
        assert!(icon.body.starts_with("<g "), "{constant} missing stroke group");
        assert!(icon.body.contains(r#"stroke="currentColor""#), "{constant} must tint via currentColor");
        assert!(icon.body.contains(r#"stroke-width="2""#), "{constant} must use 2pt strokes");
        assert!(icon.body.ends_with("</g>"), "{constant} body not closed");
    }
}

fn icon_view(_: &AppState, _: &mut Cx<AppState>) -> El {
    row()
        .key("icons")
        .size(120.0, 40.0)
        .gap(8.0)
        .child(icon(&SEARCH, 16.0).key("search-icon"))
        .child(icon(&SETTINGS, 16.0).key("settings-icon"))
        .child(icon(&PANEL_LEFT_CLOSE, 16.0).key("panel-icon"))
}

#[test]
fn glyphs_mount_and_layout_in_headless_runtime() {
    let mut rt = Runtime::new(
        AppState::default(),
        icon_view,
        (120.0, 40.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    assert!(rt.presented("icons").is_some());
    for key in ["search-icon", "settings-icon", "panel-icon"] {
        let rect = rt.presented(key).expect("icon rendered");
        assert!((rect.0[2] - 16.0).abs() < 0.5, "{key} size");
        assert!((rect.0[3] - 16.0).abs() < 0.5, "{key} size");
    }
}

#[test]
fn hato_brand_mark_icons_use_full_svg_and_tintable_wing_paths() {
    assert_eq!(HATO_MARK.name, "hato-mark");
    assert!(HATO_MARK.body.contains("<svg"), "HATO_MARK must embed the full SVG");
    assert!(HATO_MARK.body.contains("viewBox=\"0 0 24 24\""), "HATO_MARK viewBox");

    for (name, icon, start) in [
        ("hato-mark-left", &HATO_MARK_LEFT, "M 3.5 8.2"),
        ("hato-mark-right", &HATO_MARK_RIGHT, "M 12.5 12.6"),
    ] {
        assert_eq!(icon.name, name);
        assert_eq!(icon.view, 24.0, "{name} must use a 24pt viewBox");
        assert!(icon.body.starts_with("<path "), "{name} must contain a single path");
        assert!(icon.body.contains(r#"fill="currentColor""#), "{name} must tint via currentColor");
        assert!(icon.body.contains(start), "{name} missing wing path");
    }
    assert_ne!(HATO_MARK_LEFT.body, HATO_MARK_RIGHT.body);
}

fn brand_mark_view(_: &AppState, _: &mut Cx<AppState>) -> El {
    row()
        .key("brand-host")
        .size(40.0, 40.0)
        .child(hato_brand_mark(18.0))
}

#[test]
fn brand_mark_overlays_both_wings_pixel_for_pixel() {
    let mut rt = Runtime::new(
        AppState::default(),
        brand_mark_view,
        (40.0, 40.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    let mark = rt.presented("hato-brand-mark").expect("brand mark rendered");
    let left = rt.presented("hato-brand-mark-left").expect("left wing rendered");
    let right = rt.presented("hato-brand-mark-right").expect("right wing rendered");
    assert!((mark.0[2] - 18.0).abs() < 0.5 && (mark.0[3] - 18.0).abs() < 0.5, "mark size");
    assert_eq!(left.0, right.0, "wing halves must align at the same origin and size");
    assert_eq!([left.0[0], left.0[1]], [mark.0[0], mark.0[1]], "wings start at mark origin");
}
