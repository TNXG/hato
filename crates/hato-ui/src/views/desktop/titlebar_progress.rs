//! Centered onboarding step indicator for the desktop titlebar.

use rune::{El, TextStyle, el, row, text};

use crate::model::AppState;
use crate::model::onboarding::OnboardingStep;
use crate::theme::ThemePalette;

const STEPS: [(&str, &str); 3] = [
    ("welcome", "欢迎"),
    ("appearance", "外观"),
    ("connect", "邮箱"),
];

pub(super) fn progress(state: &AppState, p: &ThemePalette) -> El {
    let current = match state.onboarding.step {
        OnboardingStep::Welcome => 0,
        OnboardingStep::Appearance => 1,
        OnboardingStep::Connect => 2,
    };
    let mut nav = row()
        .key("titlebar-onboarding-progress")
        .role("navigation")
        .label(format!("引导步骤：第 {} 步，共 3 步", current + 1))
        .w_fit()
        .shrink()
        .items_center()
        .gap(8.0);
    for (index, &(key, label)) in STEPS.iter().enumerate() {
        if index > 0 {
            nav = nav.child(
                el()
                    .key(format!("titlebar-step-line-{index}"))
                    .w(18.0)
                    .h(1.0)
                    .shrink()
                    .fill(if index <= current {
                        p.text_secondary
                    } else {
                        p.border_strong
                    }),
            );
        }
        nav = nav.child(step_item(key, label, index, current, p));
    }
    nav
}

fn step_item(
    key: &str,
    label: &str,
    index: usize,
    current: usize,
    p: &ThemePalette,
) -> El {
    let active = index == current;
    let done = index < current;
    let ink = if active {
        p.text_primary
    } else if done {
        p.text_secondary
    } else {
        p.text_muted
    };
    let pip = if active {
        p.accent
    } else if done {
        p.text_secondary
    } else {
        p.border_strong
    };
    row()
        .key(format!("titlebar-step-{key}"))
        .role("listitem")
        .label(label.to_owned())
        .w_fit()
        .shrink()
        .items_center()
        .gap(6.0)
        .child(el().size(6.0, 6.0).shrink().radius(3.0).fill(pip))
        .child(
            text(label.to_owned())
                .font(TextStyle::new(12.0, if active { 600.0 } else { 400.0 }))
                .color(ink),
        )
}
