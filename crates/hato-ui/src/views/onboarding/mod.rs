//! Three-step onboarding flow: welcome showcase, appearance, and mail account connection.

mod connect;
mod server_fields;
mod step_appearance;
mod step_welcome;
mod widgets;

use hato_domain::SyncState;
use rune::tok::type_;
use rune::{El, ScrollSpec, col, el, row, text};

use crate::components::hato_brand_mark;
use crate::model::AppState;
use crate::model::onboarding::OnboardingStep;
use crate::theme::ThemePalette;

/// Full onboarding flow, split surface on desktop and stacked scrollable pages on mobile.
pub fn onboarding_view(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    if mobile {
        mobile_view(state, p)
    } else {
        desktop_view(state, p)
    }
}

fn desktop_view(state: &AppState, p: &ThemePalette) -> El {
    let body = match state.onboarding.step {
        OnboardingStep::Welcome => step_welcome::step_panel(state, p, false),
        OnboardingStep::Appearance => step_appearance::step_panel(state, p, false),
        OnboardingStep::Connect => col()
            .key("onboarding-connect-stage")
            .w_full()
            .h_full()
            .min_h(0.0)
            .fill(p.reading)
            .child(connect::step_panel(state, p, false)),
    };
    col()
        .key("onboarding-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.reading)
        .child(body)
}

fn mobile_view(state: &AppState, p: &ThemePalette) -> El {
    let step = state.onboarding.step;
    let index = step_index(step);
    let body = match step {
        OnboardingStep::Welcome => scroll_body(step_welcome::step_panel(state, p, true)),
        OnboardingStep::Appearance => scroll_body(step_appearance::step_panel(state, p, true)),
        OnboardingStep::Connect => col()
            .key("onboarding-mobile-connect")
            .w_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .child(connect::step_panel(state, p, true)),
    };
    col()
        .key("onboarding-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.reading)
        .child(mobile_header(state, p, index))
        .child(mobile_progress(index, p))
        .child(body)
}

fn step_index(step: OnboardingStep) -> usize {
    match step {
        OnboardingStep::Welcome => 0,
        OnboardingStep::Appearance => 1,
        OnboardingStep::Connect => 2,
    }
}

fn scroll_body(content: El) -> El {
    col()
        .key("onboarding-mobile-body")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

fn mobile_progress(index: usize, p: &ThemePalette) -> El {
    let fraction = (index + 1) as f32 / 3.0;
    row()
        .key("onboarding-mobile-progress")
        .w_full()
        .h(2.0)
        .shrink()
        .fill(p.border)
        .child(el().h_full().w_frac(fraction).fill(p.accent))
}

fn mobile_header(state: &AppState, p: &ThemePalette, index: usize) -> El {
    let indicator = format!("{} / 3", index + 1);
    let mut header = row()
        .key("onboarding-mobile-header")
        .w_full()
        .shrink()
        .items_center()
        .gap(8.0)
        .px(16.0)
        .pt(18.0)
        .pb(10.0)
        .child(hato_brand_mark(20.0))
        .child(text("Hato").font(type_::TITLE).color(p.text_primary))
        .child(el().grow(1.0))
        .child(
            text(indicator.clone())
                .key("onboarding-mobile-step")
                .role("status")
                .label(indicator)
                .font(type_::LABEL)
                .color(p.text_muted),
        );
    if state.onboarding.can_cancel {
        // A password login cannot be aborted mid-flight; OAuth waiting stays cancellable.
        let connecting = matches!(state.sync_state, SyncState::Connecting);
        header = header.child(
            row()
                .key("onboarding-mobile-cancel")
                .role("button")
                .label("取消")
                .w_fit()
                .h(44.0)
                .items_center()
                .gap(4.0)
                .px(14.0)
                .radius(8.0)
                .fill(p.raised)
                .border(1.0, p.border)
                .hover(p.hover)
                .press(p.selected)
                .press_scale(0.97)
                .opacity(if connecting { 0.4 } else { 1.0 })
                .disabled(connecting)
                .on_press(|s: &mut AppState| s.cancel_onboarding())
                .child(text("取消").font(type_::LABEL).color(p.text_secondary)),
        );
    } else {
        header = header.child(el().key("onboarding-mobile-cancel-absent").hidden(true));
    }
    header
}
