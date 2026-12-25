//! Maps the real `SyncState` to truthful connect-panel and preview text and tone.
use hato_domain::SyncState;
use rune::Color;

use crate::model::AppState;
use crate::theme::ThemePalette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Muted,
    Ready,
    Busy,
    Error,
}

pub(super) fn tone_color(tone: Tone, p: &ThemePalette) -> Color {
    match tone {
        Tone::Muted => p.text_muted,
        Tone::Ready => p.success,
        Tone::Busy => p.accent,
        Tone::Error => p.danger,
    }
}

/// Connected-state heading/detail with real synchronization status.
pub(super) fn connected_status(state: &AppState) -> (String, String, Tone) {
    match &state.sync_state {
        SyncState::Idle => (
            "已就绪".to_owned(),
            "收件箱已准备完成，点击下方即可开始收发邮件".to_owned(),
            Tone::Ready,
        ),
        SyncState::Connecting => (
            "正在连接服务器…".to_owned(),
            "请保持窗口打开，连接完成后即可进入收件箱".to_owned(),
            Tone::Busy,
        ),
        SyncState::Syncing { detail } => (
            "正在同步邮件…".to_owned(),
            detail.clone(),
            Tone::Busy,
        ),
        SyncState::WaitingOAuth { .. } => (
            "等待浏览器授权…".to_owned(),
            "请在浏览器中完成授权，完成后会自动返回 Hato".to_owned(),
            Tone::Busy,
        ),
        SyncState::Error(message) if super::super::widgets::is_mail_port_tls_eof(message) => (
            "同步遇到问题".to_owned(),
            "当前代理节点可能拦截了邮件端口（993 / 465 / 587），请为邮箱域名设置直连或更换节点后在设置中重试同步。".to_owned(),
            Tone::Error,
        ),
        SyncState::Error(message) => (
            "同步遇到问题".to_owned(),
            format!("{message}。仍可进入收件箱，稍后可在设置中重试同步。"),
            Tone::Error,
        ),
    }
}

/// Short preview-pane status; raw diagnostics stay in the form banner only.
pub(super) fn preview_status(state: &AppState) -> (String, Tone) {
    if state.onboarding.connected {
        return match &state.sync_state {
            SyncState::Idle => ("已连接".to_owned(), Tone::Ready),
            SyncState::Error(_) => ("同步遇到问题，请稍后重试".to_owned(), Tone::Error),
            SyncState::Connecting => ("正在连接服务器…".to_owned(), Tone::Busy),
            SyncState::Syncing { .. } => ("正在同步邮件…".to_owned(), Tone::Busy),
            SyncState::WaitingOAuth { .. } => {
                ("等待浏览器授权…".to_owned(), Tone::Busy)
            }
        };
    }
    match &state.sync_state {
        SyncState::Connecting => ("正在连接服务器…".to_owned(), Tone::Busy),
        SyncState::Syncing { .. } => ("正在同步邮件…".to_owned(), Tone::Busy),
        SyncState::WaitingOAuth { .. } => ("等待浏览器授权…".to_owned(), Tone::Busy),
        SyncState::Error(_) => ("连接失败，请检查设置".to_owned(), Tone::Error),
        SyncState::Idle => ("连接后，邮件会出现在这里".to_owned(), Tone::Muted),
    }
}
