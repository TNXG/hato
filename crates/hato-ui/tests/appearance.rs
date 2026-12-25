mod support;

use hato_domain::{Density, ThemeMode};
use hato_ui::views::appearance::{controls, preview};
use hato_ui::{AppState, UiEffect, palette};
use rune::{Cx, El, Env, Runtime, col};
use support::{click, demo_state, element, live, rect};

fn settle(rt: &mut Runtime<AppState>) {
    rt.pointer_move(-10.0, -10.0);
    for _ in 0..30 {
        rt.frame(0.016);
    }
}

fn shared_stage(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let p = palette(state.settings.theme);
    let mobile = AppState::is_mobile_width(cx.window_size().0);
    let content_w = if mobile { 390.0 } else { 740.0 };
    col()
        .key("stage-root")
        .w_full()
        .h_full()
        .fill(p.list)
        .items_center()
        .child(
            col()
                .key("stage-content")
                .w_full()
                .max_w(content_w)
                .gap(12.0)
                .px(16.0)
                .py(16.0)
                .child(controls(state, &p, mobile))
                .child(preview(state, &p, mobile)),
        )
}

#[test]
fn shared_controls_update_theme_and_density_and_save_only_on_change() {
    let mut state = demo_state();
    state.settings.theme = ThemeMode::CleanLight;
    state.settings.density = Density::Spacious;
    let mut rt = Runtime::new(state, shared_stage, (800.0, 700.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for key in [
        "theme-clean-light", "theme-graphite-seal", "theme-washi-light", "theme-sumi-dark",
        "density-spacious", "density-compact",
    ] {
        assert!(live(&rt, key), "missing shared control {key}");
        assert_eq!(element(&rt, key).role, "radio", "{key} must expose radio role");
    }
    for (key, label) in [
        ("theme-clean-light", "净白"),
        ("theme-graphite-seal", "石墨朱印"),
        ("theme-washi-light", "素笺"),
        ("theme-sumi-dark", "深墨"),
        ("density-spacious", "宽松"),
        ("density-compact", "紧凑"),
    ] {
        assert_eq!(element(&rt, key).label.as_deref(), Some(label), "{key} label");
    }
    let clean = palette(ThemeMode::CleanLight);
    assert_eq!(element(&rt, "theme-clean-light").fill, clean.reading);
    assert_eq!(
        element(&rt, "theme-graphite-seal").fill,
        clean.sidebar.alpha(0.0),
        "inactive scheme should be transparent"
    );
    assert_eq!(element(&rt, "density-spacious").fill, clean.reading);
    assert_eq!(element(&rt, "density-compact").fill, clean.sidebar.alpha(0.0));

    click(&mut rt, "theme-clean-light");
    assert_eq!(rt.state.settings.theme, ThemeMode::CleanLight);
    assert!(rt.state.drain_effects().is_empty(), "re-selecting active scheme must not save");

    click(&mut rt, "theme-graphite-seal");
    assert_eq!(rt.state.settings.theme, ThemeMode::GraphiteSeal);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    settle(&mut rt);
    let seal = palette(ThemeMode::GraphiteSeal);
    assert_eq!(element(&rt, "theme-graphite-seal").fill, seal.reading);
    assert_eq!(element(&rt, "theme-graphite-seal").rect[3], 28.0);
    assert_eq!(element(&rt, "theme-clean-light").fill, seal.sidebar.alpha(0.0));
    assert_eq!(
        element(&rt, "appearance-preview").fill,
        seal.sidebar,
        "preview follows selected palette"
    );

    click(&mut rt, "theme-sumi-dark");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    assert!(palette(ThemeMode::SumiDark).is_dark);
    click(&mut rt, "theme-washi-light");
    assert_eq!(rt.state.settings.theme, ThemeMode::WashiLight);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);

    click(&mut rt, "density-compact");
    assert_eq!(rt.state.settings.density, Density::Compact);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
    click(&mut rt, "density-compact");
    assert_eq!(rt.state.settings.density, Density::Compact);
    assert!(rt.state.drain_effects().is_empty(), "re-selecting active density must not save");
    click(&mut rt, "density-spacious");
    assert_eq!(rt.state.settings.density, Density::Spacious);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
}

#[test]
fn controls_and_preview_fit_narrow_mobile_width() {
    let state = demo_state();
    let mut rt = Runtime::new(state, shared_stage, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for key in [
        "theme-clean-light", "theme-graphite-seal", "theme-washi-light", "theme-sumi-dark",
        "density-spacious", "density-compact",
    ] {
        let r = rect(&rt, key);
        assert!(r[0] >= -0.5 && r[0] + r[2] <= 390.5, "{key} overflows viewport: {r:?}");
        assert!(r[3] >= 44.0, "{key} touch target too short: {r:?}");
    }
    let clean = rect(&rt, "theme-clean-light");
    let seal = rect(&rt, "theme-graphite-seal");
    let warm = rect(&rt, "theme-washi-light");
    let dark = rect(&rt, "theme-sumi-dark");
    assert!(clean[0] + clean[2] <= seal[0] + 0.5, "scheme options overlap");
    assert!(seal[0] + seal[2] <= warm[0] + 0.5, "scheme options overlap");
    assert!(warm[0] + warm[2] <= dark[0] + 0.5, "scheme options overlap");
    let spacious = rect(&rt, "density-spacious");
    let compact = rect(&rt, "density-compact");
    assert!(spacious[0] + spacious[2] <= compact[0] + 0.5, "density options overlap");

    let pv = rect(&rt, "appearance-preview");
    assert!((pv[3] - 215.0).abs() < 0.6, "mobile preview height {}", pv[3]);
    let content = rect(&rt, "stage-content");
    assert!(
        (pv[2] - (content[2] - 32.0)).abs() < 1.0,
        "preview should fill parent width: preview {} content {}",
        pv[2],
        content[2]
    );
    assert!(!live(&rt, "appearance-preview-side"), "mobile preview drops the folder rail");
    assert!(live(&rt, "appearance-preview-reader"));
    let last_row = rect(&rt, "appearance-preview-item-2");
    assert!(
        last_row[1] + last_row[3] <= pv[1] + pv[3] + 0.5,
        "spacious mobile preview row overflows: row {last_row:?} preview {pv:?}"
    );

    click(&mut rt, "theme-sumi-dark");
    assert_eq!(rt.state.settings.theme, ThemeMode::SumiDark);
    assert_eq!(rt.state.drain_effects(), vec![UiEffect::SaveSettings]);
}

#[test]
fn preview_is_non_interactive_and_tracks_theme_and_density() {
    let mut rt = Runtime::new(demo_state(), shared_stage, (800.0, 720.0), Env::new(false, 1.0));
    rt.frame(0.0);
    let pv = rect(&rt, "appearance-preview");
    assert!((pv[3] - 320.0).abs() < 0.6, "desktop preview height {}", pv[3]);
    let info = element(&rt, "appearance-preview");
    assert_eq!(info.role, "img");
    assert_eq!(info.label.as_deref(), Some("Hato 界面实时预览"));
    for key in [
        "appearance-preview-side", "appearance-preview-list", "appearance-preview-reader",
        "appearance-preview-row-0", "appearance-preview-snippet-0",
    ] {
        assert!(live(&rt, key), "missing preview part {key}");
    }

    let before = rt.state.clone();
    click(&mut rt, "appearance-preview-row-0");
    assert_eq!(rt.state, before, "preview must not be interactive");
    assert!(rt.state.drain_effects().is_empty());

    let spacious_h = rect(&rt, "appearance-preview-item-0")[3];
    let spacious_body_gap = rect(&rt, "appearance-preview-reader-body")[3];
    click(&mut rt, "density-compact");
    assert_eq!(rt.state.settings.density, Density::Compact);
    rt.state.drain_effects();
    let compact_h = rect(&rt, "appearance-preview-item-0")[3];
    let compact_body_gap = rect(&rt, "appearance-preview-reader-body")[3];
    assert!(
        compact_h < spacious_h,
        "compact row {compact_h} should be shorter than spacious {spacious_h}"
    );
    assert!(
        compact_body_gap < spacious_body_gap,
        "compact reader {compact_body_gap} should be shorter than spacious {spacious_body_gap}"
    );
    assert!(!live(&rt, "appearance-preview-snippet-0"), "compact preview hides snippets");
    assert!(
        live(&rt, "appearance-preview-item-4"),
        "compact desktop preview fits an extra row"
    );
    let compact_last = rect(&rt, "appearance-preview-item-4");
    let pv_rect = rect(&rt, "appearance-preview");
    assert!(
        compact_last[1] + compact_last[3] <= pv_rect[1] + pv_rect[3] + 0.5,
        "compact preview row overflows: row {compact_last:?} preview {pv_rect:?}"
    );

    let light_fill = element(&rt, "appearance-preview").fill;
    click(&mut rt, "theme-sumi-dark");
    rt.state.drain_effects();
    settle(&mut rt);
    let dark_fill = element(&rt, "appearance-preview").fill;
    assert_ne!(light_fill, dark_fill);
    assert_eq!(element(&rt, "appearance-preview").fill, palette(ThemeMode::SumiDark).sidebar);
    assert_eq!(
        element(&rt, "appearance-preview-reader").fill,
        palette(ThemeMode::SumiDark).reading
    );
    assert_eq!(
        element(&rt, "appearance-preview-list").fill,
        palette(ThemeMode::SumiDark).list
    );
}
