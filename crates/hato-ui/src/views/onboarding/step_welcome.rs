//! Step 1: half-width welcome copy beside the Hato inbox preview.

#[path = "welcome/mock.rs"]
mod mock;

use rune::{El, TextStyle, Tx, col, icon, row, text};

use crate::components::hato_brand_mark;
use crate::model::AppState;
use crate::theme::ThemePalette;
use crate::theme::icons;

pub(super) fn step_panel(_state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    if mobile {
        mobile_panel(p)
    } else {
        desktop_panel(p)
    }
}

fn desktop_panel(p: &ThemePalette) -> El {
    row()
        .key("onboarding-step-welcome")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.reading)
        .child(hero(p, false))
        .child(
            col()
                .key("onboarding-welcome-preview")
                .grow(1.0)
                .h_full()
                .min_w(0.0)
                .min_h(0.0)
                .fill(p.sidebar)
                .border_sides([0.0, 0.0, 0.0, 1.0], p.border)
                .pt(36.0)
                .pl(36.0)
                .child(mock::window(p)),
        )
}

fn mobile_panel(p: &ThemePalette) -> El {
    col()
        .key("onboarding-step-welcome")
        .w_full()
        .gap(0.0)
        .pb(24.0)
        .child(hero(p, true))
        .child(col().w_full().px(20.0).child(mock::mobile_window(p)))
}

fn hero(p: &ThemePalette, mobile: bool) -> El {
    let column = if mobile {
        col()
            .key("onboarding-welcome-hero")
            .w_full()
            .px(20.0)
            .pt(22.0)
            .pb(20.0)
    } else {
        col()
            .key("onboarding-welcome-hero")
            .w(380.0)
            .h_full()
            .shrink()
            .justify_center()
            .pl(52.0)
            .pr(40.0)
            .pt(56.0)
            .pb(48.0)
    };
    column
        .child(brand_lockup(p, mobile))
        .child(headline(p, mobile))
        .child(copy(p))
        .child(cta(p, mobile))
}

fn brand_lockup(p: &ThemePalette, mobile: bool) -> El {
    row()
        .key("onboarding-welcome-brand")
        .w_fit()
        .items_center()
        .gap(10.0)
        .child(hato_brand_mark(if mobile { 24.0 } else { 28.0 }))
        .child(
            text("Hato")
                .font(TextStyle::new(if mobile { 15.0 } else { 16.0 }, 600.0))
                .color(p.text_primary),
        )
}

fn headline(p: &ThemePalette, mobile: bool) -> El {
    let copy = if mobile {
        "把工作与私人邮箱，\n收进这一扇窗"
    } else {
        "把工作与私人邮箱，收进这一扇窗"
    };
    text(copy)
        .key("onboarding-welcome-headline")
        .font(TextStyle::new(if mobile { 24.0 } else { 28.0 }, 600.0))
        .color(p.text_primary)
        .wrap()
        .w_full()
        .pt(24.0)
}

fn copy(p: &ThemePalette) -> El {
    text(
        "Hato 是为桌面与移动端打造的原生邮件客户端。打开就能读信、写信、搜旧邮件，不用再在几个网页标签之间来回切。",
    )
    .key("onboarding-welcome-copy")
    .font(TextStyle::new(14.5, 400.0))
    .color(p.text_secondary)
    .wrap()
    .w_full()
    .pt(14.0)
}

fn cta(p: &ThemePalette, mobile: bool) -> El {
    let mut button = row()
        .key("onboarding-start")
        .role("button")
        .label("下一步")
        .w_fit()
        .h(if mobile { 44.0 } else { 40.0 })
        .items_center()
        .justify_center()
        .gap(7.0)
        .px(22.0)
        .radius(8.0)
        .fill(p.text_primary)
        .hover(p.text_primary.alpha(0.86))
        .press(p.text_primary.alpha(0.74))
        .press_scale(0.98)
        .on_press(|s: &mut AppState, tx: &mut Tx| {
            tx.animated();
            s.start_onboarding_setup();
        })
        .child(
            text("下一步")
                .font(TextStyle::new(14.0, 500.0))
                .color(p.reading),
        )
        .child(icon(&icons::CHEVRON_RIGHT, 15.0).color(p.reading));
    if mobile {
        button = button.w_full();
    }
    row()
        .key("onboarding-welcome-cta")
        .w_full()
        .pt(32.0)
        .items_center()
        .child(button)
}
