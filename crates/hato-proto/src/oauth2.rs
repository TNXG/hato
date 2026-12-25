//! Real OAuth2 authorization-code + PKCE with a loopback browser callback.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hato_domain::OAuth2Config;
use hato_secret::AccountCredentials;
use rand::RngCore;
use sha2::{Digest, Sha256};
use url::Url;

use crate::backend::ProtoError;
use crate::http_client::HttpRequest;

/// RFC 7636 PKCE verifier/challenge plus CSRF state token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkcePair {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
}

impl PkcePair {
    /// Generate a fresh S256 PKCE pair and random state using OS randomness.
    pub fn generate() -> Self {
        let verifier = random_token(32);
        let digest = Sha256::digest(verifier.as_bytes());
        let challenge = URL_SAFE_NO_PAD.encode(digest);
        let state = random_token(16);
        Self {
            verifier,
            challenge,
            state,
        }
    }
}

fn random_token(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buffer);
    URL_SAFE_NO_PAD.encode(buffer)
}

/// Identity claims parsed from an OpenID Connect `id_token` JWT payload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OAuth2Identity {
    pub email: Option<String>,
    pub name: Option<String>,
}

/// Token exchange output carrying both credentials and optional identity claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OAuth2TokenResponse {
    pub credentials: AccountCredentials,
    pub identity: OAuth2Identity,
}

/// Pending loopback OAuth2 flow holding the bound localhost listener.
pub struct OAuth2PendingFlow {
    pub auth_url: String,
    pub redirect_uri: String,
    pub state: String,
    pub verifier: String,
    listener: std::net::TcpListener,
}

impl OAuth2PendingFlow {
    /// Wait for the browser callback on the loopback `/callback` endpoint.
    pub async fn wait_for_code(self, timeout: Duration) -> Result<String, ProtoError> {
        crate::oauth_callback::wait_for_code(self.listener, self.state, timeout).await
    }
}

/// OAuth2 client helpers for loopback PKCE authorization and token exchange.
pub struct OAuth2Client;

impl OAuth2Client {
    /// Bind `127.0.0.1:0` and build the authorization URL for a PKCE flow.
    ///
    /// Microsoft ignores the port for `http://localhost` redirect URIs but not for
    /// `127.0.0.1`, so Microsoft authorization requests use `localhost` while other
    /// providers keep the RFC 8252 literal loopback address.
    pub fn begin_loopback_flow(cfg: &OAuth2Config) -> Result<OAuth2PendingFlow, ProtoError> {
        if cfg.client_id.trim().is_empty() {
            return Err(ProtoError::InvalidInput(
                "OAuth2 client_id must not be empty".to_owned(),
            ));
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let redirect_host = if cfg.auth_url.contains("login.microsoftonline.com") {
            "localhost"
        } else {
            "127.0.0.1"
        };
        let redirect_uri = format!("http://{redirect_host}:{port}/callback");
        let pkce = PkcePair::generate();
        let mut auth_url = Url::parse(&cfg.auth_url)
            .map_err(|err| ProtoError::OAuth(format!("invalid auth URL: {err}")))?;
        {
            let mut pairs = auth_url.query_pairs_mut();
            pairs
                .append_pair("response_type", "code")
                .append_pair("client_id", &cfg.client_id)
                .append_pair("redirect_uri", &redirect_uri)
                .append_pair("state", &pkce.state)
                .append_pair("code_challenge", &pkce.challenge)
                .append_pair("code_challenge_method", "S256");
            let scope = cfg.scope_string();
            if !scope.is_empty() {
                pairs.append_pair("scope", &scope);
            }
            if cfg.auth_url.contains("accounts.google.com") {
                pairs
                    .append_pair("access_type", "offline")
                    .append_pair("prompt", "consent");
            }
        }
        Ok(OAuth2PendingFlow {
            auth_url: auth_url.to_string(),
            redirect_uri,
            state: pkce.state,
            verifier: pkce.verifier,
            listener,
        })
    }

    /// Exchange an authorization code for tokens over real HTTP(S).
    pub async fn exchange_code(
        cfg: &OAuth2Config,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
    ) -> Result<AccountCredentials, ProtoError> {
        Ok(Self::exchange_code_with_identity(cfg, code, redirect_uri, verifier)
            .await?
            .credentials)
    }

    /// Exchange an authorization code for tokens and optional OIDC identity claims.
    pub async fn exchange_code_with_identity(
        cfg: &OAuth2Config,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
    ) -> Result<OAuth2TokenResponse, ProtoError> {
        let scope = cfg.scope_string();
        let mut form: Vec<(&str, &str)> = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", verifier),
            ("client_id", cfg.client_id.as_str()),
        ];
        if let Some(secret) = cfg.client_secret.as_deref() {
            form.push(("client_secret", secret));
        }
        if requires_token_scope(cfg) && !scope.is_empty() {
            form.push(("scope", scope.as_str()));
        }
        let (access_token, refresh_token, expires_at_epoch, identity) =
            request_token(cfg, &form).await?;
        Ok(OAuth2TokenResponse {
            credentials: AccountCredentials::OAuth2 {
                access_token,
                refresh_token,
                expires_at_epoch,
            },
            identity,
        })
    }

    /// Refresh an access token, preserving the old refresh token when omitted.
    pub async fn refresh_access_token(
        cfg: &OAuth2Config,
        refresh_token: &str,
    ) -> Result<AccountCredentials, ProtoError> {
        let scope = cfg.scope_string();
        let mut form: Vec<(&str, &str)> = vec![
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", cfg.client_id.as_str()),
        ];
        if let Some(secret) = cfg.client_secret.as_deref() {
            form.push(("client_secret", secret));
        }
        if requires_token_scope(cfg) && !scope.is_empty() {
            form.push(("scope", scope.as_str()));
        }
        let (access_token, new_refresh, expires_at_epoch, _) = request_token(cfg, &form).await?;
        Ok(AccountCredentials::OAuth2 {
            access_token,
            refresh_token: new_refresh.or_else(|| Some(refresh_token.to_owned())),
            expires_at_epoch,
        })
    }

    /// Open an authorization URL using `xdg-open`, `open`, or Windows `start`.
    pub fn open_system_browser(url: &str) -> Result<(), ProtoError> {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(ProtoError::OAuth(format!(
                "refusing to open non-http(s) URL: {url}"
            )));
        }
        if cfg!(target_os = "windows") {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", url])
                .spawn()?;
        } else if cfg!(target_os = "macos") {
            std::process::Command::new("open").arg(url).spawn()?;
        } else {
            std::process::Command::new("xdg-open").arg(url).spawn()?;
        }
        Ok(())
    }
}

fn requires_token_scope(cfg: &OAuth2Config) -> bool {
    let auth_url = cfg.auth_url.to_ascii_lowercase();
    let token_url = cfg.token_url.to_ascii_lowercase();
    auth_url.contains("microsoftonline.com")
        || token_url.contains("microsoftonline.com")
        || cfg.provider_id.eq_ignore_ascii_case("outlook")
        || cfg.provider_id.eq_ignore_ascii_case("microsoft")
}

async fn request_token(
    cfg: &OAuth2Config,
    form: &[(&str, &str)],
) -> Result<(String, Option<String>, Option<i64>, OAuth2Identity), ProtoError> {
    let encoded = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(form)
        .finish();
    let response = HttpRequest::new("POST", cfg.token_url.as_str())
        .body("application/x-www-form-urlencoded", encoded.into_bytes())
        .send()
        .await?;
    let status = response.status;
    let body = response.text();
    let json: serde_json::Value = serde_json::from_str(&body).map_err(|err| {
        ProtoError::OAuth(format!(
            "token endpoint returned invalid JSON (HTTP {status}): {err}"
        ))
    })?;
    let error = json.get("error").and_then(serde_json::Value::as_str);
    if !(200..300).contains(&status) || error.is_some() {
        let code = error.unwrap_or("token_request_failed");
        let detail = json
            .get("error_description")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        return Err(ProtoError::OAuth(format!(
            "token endpoint HTTP {status}: {code} {detail}"
        )));
    }
    let access_token = json
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ProtoError::OAuth("token response missing access_token".to_owned()))?
        .to_owned();
    let refresh_token = json
        .get("refresh_token")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let expires_at_epoch = json
        .get("expires_in")
        .and_then(serde_json::Value::as_i64)
        .map(|seconds| now_epoch().saturating_add(seconds));
    let identity = json
        .get("id_token")
        .and_then(serde_json::Value::as_str)
        .map(parse_id_token_identity)
        .unwrap_or_default();
    Ok((access_token, refresh_token, expires_at_epoch, identity))
}

fn parse_id_token_identity(id_token: &str) -> OAuth2Identity {
    let Some(payload) = id_token.split('.').nth(1) else {
        return OAuth2Identity::default();
    };
    let Ok(bytes) = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')) else {
        return OAuth2Identity::default();
    };
    let Ok(claims) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return OAuth2Identity::default();
    };
    let email = ["email", "preferred_username", "upn"]
        .into_iter()
        .find_map(|field| {
            claims
                .get(field)
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty() && value.contains('@'))
                .map(str::to_owned)
        });
    let name = claims
        .get("name")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    OAuth2Identity { email, name }
}

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}
