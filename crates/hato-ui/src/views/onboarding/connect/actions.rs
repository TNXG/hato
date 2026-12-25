//! Connect footer actions: guarded back, desktop cancel, and submit state.
use hato_domain::SyncState;
use rune::tok::type_;
use rune::{El, Tx, icon, row, text};

use crate::model::AppState;
use crate::theme::ThemePalette;
use crate::theme::icons;

pub(super) fn bar(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let busy = state.onboarding_login_busy();
    let height = if mobile { 44.0 } else { 36.0 };
    let mut bar = row()
        .key("onboarding-actions")
        .w_full()
        .items_center()
        .justify_end()
        .gap(8.0);
    if !state.onboarding.can_cancel && !busy {
        bar = bar.child(
            row()
                .key("onboarding-back-appearance")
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
                .press_scale(0.97)
                .on_press(|s: &mut AppState, tx: &mut Tx| {
                    tx.animated();
                    s.back_to_onboarding_appearance();
                })
                .child(icon(&icons::ARROW_LEFT, 14.0).color(p.text_secondary))
                .child(text("上一步").font(type_::LABEL).color(p.text_secondary)),
        );
    }
    if state.onboarding.can_cancel && !mobile {
        let can_exit = state.can_cancel_onboarding_now();
        bar = bar.child(
            row()
                .key("onboarding-cancel")
                .role("button")
                .label("取消")
                .w_fit()
                .h(height)
                .items_center()
                .px(14.0)
                .radius(8.0)
                .fill(p.raised)
                .border(1.0, p.border)
                .opacity(if can_exit { 1.0 } else { 0.4 })
                .hover(p.hover)
                .press(p.selected)
                .press_scale(0.97)
                .disabled(!can_exit)
                .on_press(|s: &mut AppState| s.cancel_onboarding())
                .child(text("取消").font(type_::LABEL).color(p.text_secondary)),
        );
    }
    let enabled = state.can_submit_onboarding();
    let label = match state.sync_state {
        SyncState::Connecting => "正在连接…",
        SyncState::Syncing { .. } => "正在同步…",
        SyncState::WaitingOAuth { .. } => "等待授权…",
        _ => "连接",
    };
    bar.child(
        row()
            .key("onboarding-submit")
            .role("button")
            .label(label)
            .w_fit()
            .h(height)
            .items_center()
            .justify_center()
            .px(18.0)
            .radius(8.0)
            .fill(p.text_primary)
            .hover(p.text_primary.alpha(0.86))
            .press(p.text_primary.alpha(0.74))
            .press_scale(0.975)
            .opacity(if enabled { 1.0 } else { 0.4 })
            .disabled(!enabled)
            .on_press(|s: &mut AppState| s.submit_onboarding())
            .child(text(label).font(type_::TITLE).color(p.reading)),
    )
}
