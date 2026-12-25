//! Step 2: pick a color scheme and density with a live sample-inbox preview.

use rune::{El, TextStyle, Tx, col, icon, row, text};

use crate::model::AppState;
use crate::theme::ThemePalette;
use crate::theme::icons;
use crate::views::appearance;

pub(super) fn step_panel(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let header = col()
        .key("onboarding-appearance-header")
        .w_full()
        .gap(3.0)
        .child(
            text("选择外观与布局密度")
                .font(TextStyle::new(if mobile { 19.0 } else { 20.0 }, 600.0))
                .color(p.text_primary),
        )
        .child(
            text("挑一个顺眼的样式，之后随时可在「设置 → 外观」中调整。")
                .font(TextStyle::new(if mobile { 13.0 } else { 13.5 }, 400.0))
                .color(p.text_secondary)
                .wrap()
                .w_full(),
        );
    let preview = appearance::preview(state, p, mobile);
    let controls = appearance::controls(state, p, mobile);
    if mobile {
        return col()
            .key("onboarding-step-appearance")
            .w_full()
            .gap(14.0)
            .px(16.0)
            .pt(14.0)
            .pb(20.0)
            .child(header)
            .child(preview)
            .child(controls)
            .child(nav_actions(p, true));
    }
    col()
        .key("onboarding-step-appearance")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.reading)
        .center()
        .px(32.0)
        .py(24.0)
        .child(
            col()
                .key("onboarding-appearance-container")
                .w_full()
                .max_w(740.0)
                .gap(18.0)
                .child(header)
                .child(preview)
                .child(
                    row()
                        .key("onboarding-appearance-controls-bar")
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(14.0)
                        .flex_wrap()
                        .child(
                            row()
                                .key("onboarding-appearance-groups")
                                .grow(1.0)
                                .min_w(0.0)
                                .items_center()
                                .child(controls),
                        )
                        .child(nav_actions(p, false)),
                ),
        )
}

fn nav_actions(p: &ThemePalette, mobile: bool) -> El {
    let height = if mobile { 40.0 } else { 36.0 };
    let back = row()
        .key("onboarding-back-welcome")
        .role("button")
        .label("上一步")
        .w_fit()
        .h(height)
        .items_center()
        .gap(5.0)
        .px(12.0)
        .radius(8.0)
        .hover(p.hover)
        .press(p.selected)
        .press_scale(0.98)
        .on_press(|s: &mut AppState, tx: &mut Tx| {
            tx.animated();
            s.back_to_onboarding_welcome();
        })
        .child(icon(&icons::ARROW_LEFT, 14.0).color(p.text_secondary))
        .child(
            text("上一步")
                .font(TextStyle::new(13.0, 400.0))
                .color(p.text_secondary),
        );
    let next = row()
        .key("onboarding-connect-next")
        .role("button")
        .label("下一步")
        .w_fit()
        .h(height)
        .items_center()
        .justify_center()
        .gap(6.0)
        .px(18.0)
        .radius(8.0)
        .fill(p.text_primary)
        .hover(p.text_primary.alpha(0.86))
        .press(p.text_primary.alpha(0.74))
        .press_scale(0.98)
        .on_press(|s: &mut AppState, tx: &mut Tx| {
            tx.animated();
            s.open_onboarding_connect();
        })
        .child(
            text("下一步")
                .font(TextStyle::new(13.5, 500.0))
                .color(p.reading),
        )
        .child(icon(&icons::CHEVRON_RIGHT, 15.0).color(p.reading));
    let bar = row()
        .key("onboarding-appearance-nav")
        .items_center()
        .gap(8.0)
        .shrink();
    if mobile {
        bar.w_full().justify_between().child(back).child(next)
    } else {
        bar.child(back).child(next)
    }
}
