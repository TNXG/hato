use hato_domain::SyncState;
use hato_ui::model::onboarding::set_edit_text;
use hato_ui::AppState;
use rune::Runtime;

use crate::helpers::{connect_state, desktop_rt, mobile_rt};
use crate::support::{element, rect};

fn seeded_state() -> AppState {
    let mut state = connect_state(true);
    set_edit_text(&mut state.onboarding.email, "demo@example.org");
    state.on_onboarding_email_changed();
    set_edit_text(&mut state.onboarding.password, "secret-9");
    state
}

#[test]
fn long_error_banner_preserves_full_text_wraps_and_preview_stays_short() {
    let token = "z".repeat(140);
    let error = format!(
        "IMAP 连接失败：I/O error: Connection refused (os error 111) 诊断 {token} 请检查网络"
    );
    let mut state = seeded_state();
    state.sync_state = SyncState::Error(error.clone());
    let rt = desktop_rt(state);
    let title_text = format!("登录失败：{error}");
    let advice = "请检查邮箱地址、密码或服务器设置后重试";

    let banner = rect(&rt, "onboarding-sync-banner");
    let form = rect(&rt, "onboarding-connect-form");
    assert!(
        banner[0] >= form[0] - 0.5 && banner[0] + banner[2] <= form[0] + form[2] + 0.5,
        "banner escapes form: banner={banner:?} form={form:?}"
    );

    let title = element(&rt, "onboarding-sync-title");
    assert_eq!(title.text.as_deref(), Some(title_text.as_str()));
    let title_rect = title.rect;
    let title_size = title.text_size.expect("wrapped title text_size");
    assert!(title.wrap && !title.truncate && !title.text_cut);
    assert!(
        title_size[0] <= title_rect[2] + 1.0,
        "title text wider than box: size={title_size:?} rect={title_rect:?}"
    );
    assert!(
        title_size[1] > 40.0 && title_rect[3] > 40.0,
        "long title should span multiple lines: size={title_size:?} rect={title_rect:?}"
    );
    assert!(
        title_rect[0] >= banner[0] && title_rect[0] + title_rect[2] <= banner[0] + banner[2],
        "title escapes banner: title={title_rect:?} banner={banner:?}"
    );
    assert!(
        title_rect[1] >= banner[1] && title_rect[1] + title_rect[3] <= banner[1] + banner[3],
        "title escapes banner vertically: title={title_rect:?} banner={banner:?}"
    );

    let detail = element(&rt, "onboarding-sync-detail");
    assert_eq!(detail.text.as_deref(), Some(advice));
    let detail_rect = detail.rect;
    let detail_size = detail.text_size.expect("wrapped detail text_size");
    assert!(detail.wrap && !detail.truncate && !detail.text_cut);
    assert!(detail_size[0] <= detail_rect[2] + 1.0);
    assert!(
        detail_rect[0] >= banner[0]
            && detail_rect[0] + detail_rect[2] <= banner[0] + banner[2],
        "detail escapes banner: detail={detail_rect:?} banner={banner:?}"
    );
    assert!(
        detail_rect[1] >= banner[1] && detail_rect[1] + detail_rect[3] <= banner[1] + banner[3],
        "detail escapes banner vertically: detail={detail_rect:?} banner={banner:?}"
    );

    let preview = rect(&rt, "onboarding-preview");
    let status = element(&rt, "onboarding-preview-status");
    assert_eq!(status.label.as_deref(), Some("连接失败，请检查设置"));
    let status_text = element(&rt, "onboarding-preview-status-text");
    let status_rect = status_text.rect;
    let status_size = status_text.text_size.expect("preview status text_size");
    assert!(status_text.wrap && !status_text.truncate && !status_text.text_cut);
    assert!(
        status_size[0] <= status_rect[2] + 1.0,
        "preview status text wider than box: size={status_size:?} rect={status_rect:?}"
    );
    assert!(
        status_rect[0] >= preview[0] && status_rect[0] + status_rect[2] <= preview[0] + preview[2],
        "preview status escapes preview: status={status_rect:?} preview={preview:?}"
    );
    assert!(
        !status.label.as_deref().unwrap().contains("Connection refused")
            && !status.label.as_deref().unwrap().contains(&token)
    );
}

fn assert_oauth_prompt(rt: &Runtime<AppState>, auth_url: &str, has_preview: bool) {
    let banner = rect(rt, "onboarding-sync-banner");
    assert_eq!(
        element(rt, "onboarding-sync-banner").label.as_deref(),
        Some("等待浏览器授权…")
    );
    let detail = element(rt, "onboarding-sync-detail");
    let text = detail.text.clone().unwrap_or_default();
    assert!(text.contains("浏览器"), "missing action prompt: {text}");
    assert!(!text.contains(auth_url), "raw OAuth URL leaked: {text}");
    let size = detail.text_size.expect("OAuth detail text_size");
    assert!(size[0] <= detail.rect[2] + 1.0);
    assert!(detail.rect[0] >= banner[0]
        && detail.rect[0] + detail.rect[2] <= banner[0] + banner[2]);
    if has_preview {
        let preview = rect(rt, "onboarding-preview");
        let status = element(rt, "onboarding-preview-status");
        assert_eq!(status.label.as_deref(), Some("等待浏览器授权…"));
        assert!(!status.label.as_deref().unwrap().contains(auth_url));
        let status_rect = status.rect;
        assert!(status_rect[0] >= preview[0]
            && status_rect[0] + status_rect[2] <= preview[0] + preview[2]);
    }
    assert_eq!(
        element(rt, "onboarding-cancel-oauth").label.as_deref(),
        Some("取消授权")
    );
}

#[test]
fn waiting_oauth_shows_action_prompt_not_raw_url_on_desktop_and_mobile() {
    let auth_url = format!(
        "https://accounts.example.org/oauth?code_challenge={}",
        "q".repeat(160)
    );
    let mut desktop_state = seeded_state();
    desktop_state.sync_state = SyncState::WaitingOAuth {
        auth_url: auth_url.clone(),
    };
    let desktop = desktop_rt(desktop_state);
    assert_oauth_prompt(&desktop, &auth_url, true);

    let mut mobile_state = seeded_state();
    mobile_state.sync_state = SyncState::WaitingOAuth {
        auth_url: auth_url.clone(),
    };
    let mobile = mobile_rt(mobile_state);
    assert_oauth_prompt(&mobile, &auth_url, false);
}
