#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hato_domain::OAuth2Config;
use hato_proto::{OAuth2Client, PkcePair, ProtoError};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use url::Url;

fn sample_config() -> OAuth2Config {
    OAuth2Config {
        provider_id: "gmail".to_owned(),
        auth_url: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
        token_url: "https://oauth2.googleapis.com/token".to_owned(),
        client_id: "client-123".to_owned(),
        client_secret: None,
        scopes: vec!["openid".to_owned(), "email".to_owned()],
    }
}

async fn http_callback(redirect_uri: &str, query: &str) -> String {
    let url = Url::parse(redirect_uri).unwrap();
    let address = format!(
        "{}:{}",
        url.host_str().unwrap(),
        url.port().expect("loopback redirect has a port")
    );
    let mut stream = TcpStream::connect(address).await.unwrap();
    let request = format!(
        "GET /callback?{query} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.unwrap();
    String::from_utf8_lossy(&response).into_owned()
}

#[test]
fn pkce_pair_matches_rfc7636_s256() {
    let first = PkcePair::generate();
    let second = PkcePair::generate();
    assert!((43..=128).contains(&first.verifier.len()));
    assert!(first.verifier.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
    }));
    let digest = Sha256::digest(first.verifier.as_bytes());
    assert_eq!(first.challenge, URL_SAFE_NO_PAD.encode(digest));
    assert!(!first.state.is_empty());
    assert_ne!(first.verifier, second.verifier);
    assert_ne!(first.state, second.state);
}

#[tokio::test]
async fn begin_loopback_flow_builds_authorization_url() {
    let cfg = sample_config();
    let flow = OAuth2Client::begin_loopback_flow(&cfg).unwrap();
    assert!(flow.redirect_uri.starts_with("http://127.0.0.1:"));
    assert!(flow.redirect_uri.ends_with("/callback"));
    let auth_url = Url::parse(&flow.auth_url).unwrap();
    let params: HashMap<String, String> = auth_url.query_pairs().into_owned().collect();
    assert_eq!(params.get("response_type").map(String::as_str), Some("code"));
    assert_eq!(params.get("client_id").map(String::as_str), Some("client-123"));
    assert_eq!(
        params.get("redirect_uri").map(String::as_str),
        Some(flow.redirect_uri.as_str())
    );
    assert_eq!(params.get("state").map(String::as_str), Some(flow.state.as_str()));
    assert_eq!(params.get("scope").map(String::as_str), Some("openid email"));
    assert_eq!(params.get("code_challenge_method").map(String::as_str), Some("S256"));
    assert_eq!(params.get("access_type").map(String::as_str), Some("offline"));
    assert_eq!(params.get("prompt").map(String::as_str), Some("consent"));
    let expected_challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(flow.verifier.as_bytes()));
    assert_eq!(
        params.get("code_challenge").map(String::as_str),
        Some(expected_challenge.as_str())
    );

    let mut cfg = sample_config();
    cfg.client_id = " ".to_owned();
    assert!(matches!(
        OAuth2Client::begin_loopback_flow(&cfg),
        Err(ProtoError::InvalidInput(_))
    ));
}

#[tokio::test]
async fn microsoft_loopback_uses_localhost_for_ephemeral_port() {
    let mut cfg = sample_config();
    cfg.auth_url = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize".to_owned();
    let flow = OAuth2Client::begin_loopback_flow(&cfg).unwrap();
    assert!(flow.redirect_uri.starts_with("http://localhost:"));
    assert!(flow.redirect_uri.ends_with("/callback"));
    let auth_url = Url::parse(&flow.auth_url).unwrap();
    let params: HashMap<String, String> = auth_url.query_pairs().into_owned().collect();
    assert_eq!(
        params.get("redirect_uri").map(String::as_str),
        Some(flow.redirect_uri.as_str())
    );
}

#[tokio::test]
async fn loopback_wait_for_code_serves_chinese_success_page() {
    let flow = OAuth2Client::begin_loopback_flow(&sample_config()).unwrap();
    let redirect = flow.redirect_uri.clone();
    let state = flow.state.clone();
    let handle = tokio::spawn(async move { flow.wait_for_code(Duration::from_secs(5)).await });

    let response = http_callback(&redirect, &format!("code=auth-code-1&state={state}")).await;
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.contains("Content-Type: text/html; charset=utf-8"));
    assert!(response.contains("授权成功"));
    assert!(response.contains("关闭此页面"));
    assert!(response.contains("Hato"));
    assert_eq!(handle.await.unwrap().unwrap(), "auth-code-1");
}

#[tokio::test]
async fn loopback_wait_for_code_rejects_state_mismatch() {
    let flow = OAuth2Client::begin_loopback_flow(&sample_config()).unwrap();
    let redirect = flow.redirect_uri.clone();
    let handle = tokio::spawn(async move { flow.wait_for_code(Duration::from_secs(5)).await });

    let response = http_callback(&redirect, "code=auth-code-1&state=wrong-state").await;
    assert!(response.starts_with("HTTP/1.1 400 Bad Request"), "{response}");
    assert!(response.contains("授权失败"));
    assert!(response.contains("state 校验失败"));
    match handle.await.unwrap() {
        Err(ProtoError::OAuth(message)) => assert!(message.contains("state mismatch")),
        other => panic!("expected OAuth state error, got {other:?}"),
    }
}

#[tokio::test]
async fn loopback_wait_for_code_ignores_favicon_and_handles_error_callback() {
    let flow = OAuth2Client::begin_loopback_flow(&sample_config()).unwrap();
    let redirect = flow.redirect_uri.clone();
    let state = flow.state.clone();
    let handle = tokio::spawn(async move { flow.wait_for_code(Duration::from_secs(5)).await });

    let url = Url::parse(&redirect).unwrap();
    let address = format!("{}:{}", url.host_str().unwrap(), url.port().unwrap());
    let mut favicon = TcpStream::connect(&address).await.unwrap();
    favicon
        .write_all(b"GET /favicon.ico HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .await
        .unwrap();
    let mut favicon_reply = Vec::new();
    favicon.read_to_end(&mut favicon_reply).await.unwrap();
    assert!(String::from_utf8_lossy(&favicon_reply).starts_with("HTTP/1.1 404 Not Found"));

    let response = http_callback(
        &redirect,
        &format!("error=access_denied&error_description=user+cancelled&state={state}"),
    )
    .await;
    assert!(response.starts_with("HTTP/1.1 400 Bad Request"), "{response}");
    assert!(response.contains("授权失败"));
    assert!(response.contains("access_denied"));
    match handle.await.unwrap() {
        Err(ProtoError::OAuth(message)) => assert!(message.contains("access_denied")),
        other => panic!("expected OAuth error callback, got {other:?}"),
    }
}

#[tokio::test]
async fn loopback_wait_for_code_times_out() {
    let flow = OAuth2Client::begin_loopback_flow(&sample_config()).unwrap();
    match flow.wait_for_code(Duration::from_millis(50)).await {
        Err(ProtoError::OAuth(message)) => assert!(message.contains("timed out")),
        other => panic!("expected timeout error, got {other:?}"),
    }
}
