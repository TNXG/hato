#![forbid(unsafe_code)]
//! Async login flows and credential refresh used by [`crate::sync_worker::SyncWorker`].

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hato_domain::{Account, AccountId, AuthMethod, ProtocolKind};
use hato_proto::{
    HttpMailClient, HttpMailProvider, ImapTlsClient, OAuth2Client, SmtpTlsClient,
};
use hato_secret::{AccountCredentials, SecretStore};
use hato_ui::OnboardingSubmission;
use tokio::sync::mpsc;

use crate::sync_worker::SyncEvent;

/// Build a stable account identifier slug from an email address.
pub fn slug_account_id(email: &str) -> AccountId {
    let mut slug = String::new();
    for ch in email.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let base = if slug.is_empty() { "account" } else { slug };
    AccountId::new(format!("acc-{base}"))
}

fn build_account(submission: &OnboardingSubmission) -> Account {
    let email = submission.email.trim().to_owned();
    let display_name = if submission.display_name.trim().is_empty() {
        email.clone()
    } else {
        submission.display_name.trim().to_owned()
    };
    Account {
        id: slug_account_id(&email),
        display_name,
        email,
        protocol: ProtocolKind::ImapSmtp,
        signature: String::new(),
        server: Some(submission.server.clone()),
    }
}

fn finish_login(
    submission: &OnboardingSubmission,
    creds: &AccountCredentials,
    secret: &Arc<dyn SecretStore>,
) -> Result<Account, String> {
    let account = build_account(submission);
    account.validate().map_err(|error| error.to_string())?;
    secret
        .set(&account.id, creds)
        .map_err(|error| format!("凭据保存失败：{error}"))?;
    Ok(account)
}

/// Test IMAP/SMTP with password credentials, then persist the account credentials.
pub async fn run_password_login(
    submission: OnboardingSubmission,
    secret: &Arc<dyn SecretStore>,
) -> Result<Account, String> {
    let creds = AccountCredentials::Password(submission.password.clone());
    ImapTlsClient::test_connection(&submission.server.imap, &submission.server.username, &creds)
        .await
        .map_err(|error| format!("IMAP 连接失败：{error}"))?;
    SmtpTlsClient::test_connection(&submission.server.smtp, &submission.server.username, &creds)
        .await
        .map_err(|error| format!("SMTP 连接失败：{error}"))?;
    finish_login(&submission, &creds, secret)
}

/// Run the OAuth2 loopback PKCE flow, test IMAP, and persist the tokens.
pub async fn run_oauth2_login(
    submission: OnboardingSubmission,
    secret: &Arc<dyn SecretStore>,
    sender: mpsc::Sender<SyncEvent>,
    preference: hato_domain::OAuthSyncPreference,
) -> Result<Account, String> {
    let AuthMethod::OAuth2(cfg) = &submission.server.auth else {
        return Err("OAuth2 登录缺少授权配置".to_owned());
    };
    let flow = OAuth2Client::begin_loopback_flow(cfg)
        .map_err(|error| format!("无法发起 OAuth2 授权：{error}"))?;
    let auth_url = flow.auth_url.clone();
    let redirect_uri = flow.redirect_uri.clone();
    let verifier = flow.verifier.clone();
    if sender
        .send(SyncEvent::OAuthUrlReady(auth_url.clone()))
        .await
        .is_err()
    {
        return Err("登录任务已取消".to_owned());
    }
    let _ = OAuth2Client::open_system_browser(&auth_url);
    let code = flow
        .wait_for_code(Duration::from_secs(300))
        .await
        .map_err(|error| format!("等待浏览器授权失败：{error}"))?;
    let exchanged = OAuth2Client::exchange_code_with_identity(cfg, &code, &redirect_uri, &verifier)
        .await
        .map_err(|error| format!("授权码换取令牌失败：{error}"))?;
    let mut submission = submission;
    if let Some(email) = exchanged.identity.email {
        submission.email = email.clone();
        submission.server.username = email;
    }
    if submission.display_name.trim().is_empty()
        && let Some(name) = exchanged.identity.name
    {
        submission.display_name = name;
    }
    if submission.email.trim().is_empty() {
        return Err("未能获取邮箱地址，请先填写邮箱地址后再试".to_owned());
    }
    let creds = exchanged.credentials;
    verify_mail_access(&submission, &creds, preference).await?;
    finish_login(&submission, &creds, secret)
}

async fn verify_mail_access(
    submission: &OnboardingSubmission,
    creds: &AccountCredentials,
    preference: hato_domain::OAuthSyncPreference,
) -> Result<(), String> {
    let http = HttpMailProvider::for_server(&submission.server)
        .filter(|provider| provider.has_sync_scope(&submission.server));
    let mut order = Vec::new();
    if let Some(provider) = http {
        if matches!(preference, hato_domain::OAuthSyncPreference::ImapSmtp) {
            order.push((false, None));
            order.push((true, Some(provider)));
        } else {
            order.push((true, Some(provider)));
            order.push((false, None));
        }
    } else {
        order.push((false, None));
    }
    let mut errors = Vec::new();
    for (use_http, provider) in order {
        let result = if use_http {
            let Some(provider) = provider else {
                continue;
            };
            let token = match creds {
                AccountCredentials::OAuth2 { access_token, .. } => access_token.clone(),
                _ => return Err("HTTP 邮件接口需要 OAuth2 凭据".to_owned()),
            };
            HttpMailClient::new(provider, token)
                .sync_inbox(
                    &AccountId::new("oauth-probe"),
                    &hato_domain::FolderId::new("oauth-probe-inbox"),
                    &hato_proto::SyncCursor::initial(),
                    1,
                )
                .await
                .map(|_| ())
                .map_err(|error| format!("{} 验证失败：{error}", provider.label()))
        } else {
            ImapTlsClient::test_connection(
                &submission.server.imap,
                &submission.server.username,
                creds,
            )
            .await
            .map_err(|error| format!("IMAP 连接失败：{error}"))
        };
        match result {
            Ok(()) => return Ok(()),
            Err(message) => errors.push(message),
        }
    }
    Err(errors.join("；"))
}

/// Load credentials for `account`, refreshing an expiring OAuth2 access token.
pub async fn resolve_credentials(
    account: &Account,
    secret: &Arc<dyn SecretStore>,
) -> Result<AccountCredentials, String> {
    let server = account
        .server
        .as_ref()
        .ok_or_else(|| "账户未配置 IMAP/SMTP 服务器".to_owned())?;
    let mut creds = secret
        .get(&account.id)
        .map_err(|error| format!("读取凭据失败：{error}"))?
        .ok_or_else(|| "未找到账户凭据".to_owned())?;
    let expired_refresh = match &creds {
        AccountCredentials::OAuth2 {
            expires_at_epoch: Some(expires),
            refresh_token: Some(refresh),
            ..
        } if *expires <= now_epoch().saturating_add(60) => Some(refresh.clone()),
        _ => None,
    };
    if let Some(refresh) = expired_refresh
        && let AuthMethod::OAuth2(cfg) = &server.auth
    {
        let updated = OAuth2Client::refresh_access_token(cfg, &refresh)
            .await
            .map_err(|error| format!("刷新 OAuth2 令牌失败：{error}"))?;
        secret
            .set(&account.id, &updated)
            .map_err(|error| format!("保存刷新后的凭据失败：{error}"))?;
        creds = updated;
    }
    Ok(creds)
}

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}
