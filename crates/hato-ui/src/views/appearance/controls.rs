//! Segmented radio groups for appearance: four color schemes with swatches and two densities.

use hato_domain::{Density, DesktopLayout, ThemeMode};
use rune::tok::type_;
use rune::{Color, El, TextStyle, col, el, row, text};

use super::{select_density, select_layout, select_theme};
use crate::model::AppState;
use crate::theme::{ThemePalette, palette};

pub(super) fn controls(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    controls_inner(state, p, mobile, false)
}

pub(super) fn controls_with_layout(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    controls_inner(state, p, mobile, true)
}

fn controls_inner(state: &AppState, p: &ThemePalette, mobile: bool, show_layout: bool) -> El {
    let scheme = control_group(
        "配色",
        "配色方案",
        theme_segment(state, p, mobile),
        p,
        mobile,
    );
    let density = control_group(
        "密度",
        "布局密度",
        density_segment(state, p, mobile),
        p,
        mobile,
    );
    let mut container = if mobile {
        col().key("appearance-controls").w_full().gap(10.0)
    } else {
        row()
            .key("appearance-controls")
            .w_full()
            .gap(16.0)
            .items_center()
            .flex_wrap()
    };
    container = container.child(scheme).child(density);
    if show_layout {
        let layout = control_group(
            "桌面布局",
            "桌面布局",
            layout_segment(state, p, mobile),
            p,
            mobile,
        )
        .key("settings-appearance-layout");
        container = container.child(layout);
    }
    container
}

fn control_group(
    label: &'static str,
    aria: &'static str,
    segment: El,
    p: &ThemePalette,
    mobile: bool,
) -> El {
    let mut group = row().w_fit().items_center().gap(8.0);
    if mobile {
        group = group.flex_wrap();
    }
    group
        .child(text(label).font(type_::LABEL).color(p.text_muted))
        .child(segment.role("radiogroup").label(aria))
}

fn theme_segment(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    segment("appearance-theme-segment", p)
        .children(ThemeMode::ALL.into_iter().map(|mode| {
            let key = match mode {
                ThemeMode::CleanLight => "theme-clean-light",
                ThemeMode::GraphiteSeal => "theme-graphite-seal",
                ThemeMode::WashiLight => "theme-washi-light",
                ThemeMode::SumiDark => "theme-sumi-dark",
            };
            option(
                key,
                mode.label(),
                state.settings.theme == mode,
                Some(swatch(mode)),
                p,
                mobile,
            )
            .on_press(move |s: &mut AppState| select_theme(s, mode))
        }))
}

fn density_segment(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    segment("appearance-density-segment", p)
        .children(Density::ALL.into_iter().map(|density| {
            let key = match density {
                Density::Spacious => "density-spacious",
                Density::Compact => "density-compact",
            };
            option(
                key,
                density.label(),
                state.settings.density == density,
                None,
                p,
                mobile,
            )
            .on_press(move |s: &mut AppState| select_density(s, density))
        }))
}

fn layout_segment(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let three_pane = state.settings.layout == DesktopLayout::ThreePane;
    segment("appearance-layout-segment", p)
        .child(
            option("layout-three-pane", "三栏列表", three_pane, None, p, mobile)
                .on_press(|s: &mut AppState| select_layout(s, DesktopLayout::ThreePane)),
        )
        .child(
            option(
                "layout-horizontal-table",
                "上下表格",
                !three_pane,
                None,
                p,
                mobile,
            )
            .on_press(|s: &mut AppState| select_layout(s, DesktopLayout::HorizontalTable)),
        )
}

fn segment(key: &'static str, p: &ThemePalette) -> El {
    row()
        .key(key)
        .w_fit()
        .padding(2.0)
        .gap(2.0)
        .radius(8.0)
        .fill(p.sidebar)
        .border(1.0, p.border)
}

fn option(
    key: &'static str,
    label: &str,
    active: bool,
    dot: Option<Color>,
    p: &ThemePalette,
    mobile: bool,
) -> El {
    let style = TextStyle::new(12.5, if active { 500.0 } else { 400.0 });
    let ink = if active {
        p.text_primary
    } else {
        p.text_secondary
    };
    let mut button = row()
        .key(key)
        .role("radio")
        .label(label.to_owned())
        .checked(active)
        .w_fit()
        .h(if mobile { 44.0 } else { 28.0 })
        .items_center()
        .gap(5.0)
        .px(if mobile { 11.0 } else { 10.0 })
        .radius(6.0)
        .fill(if active { p.reading } else { p.sidebar.alpha(0.0) })
        .border(1.0, if active { p.border } else { p.border.alpha(0.0) })
        .hover(if active { p.reading } else { p.hover })
        .press(p.selected)
        .press_scale(0.98);
    if let Some(color) = dot {
        button = button.child(
            el()
                .size(9.0, 9.0)
                .shrink()
                .radius(4.5)
                .fill(color)
                .border(1.0, p.border_strong),
        );
    }
    button.child(
        text(label.to_owned())
            .font(style)
            .color(ink),
    )
}

fn swatch(mode: ThemeMode) -> Color {
    let pal = palette(mode);
    match mode {
        ThemeMode::CleanLight => pal.reading,
        ThemeMode::GraphiteSeal => pal.accent,
        ThemeMode::WashiLight => pal.sidebar,
        ThemeMode::SumiDark => pal.list,
    }
}
