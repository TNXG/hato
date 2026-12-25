#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use hato_domain::OAuth2Config;
use hato_proto::{OAuth2Client, ProtoError};
use hato_secret::AccountCredentials;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn read_http_request(stream: &mut TcpStream) -> (String, String) {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let read = stream.read(&mut chunk).await.unwrap();
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            let header = String::from_utf8_lossy(&buffer[..position]).into_owned();
            let mut body = buffer[position + 4..].to_vec();
            let length = header
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.trim()
                        .eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())
                        .flatten()
                })
                .unwrap_or(0);
            while body.len() < length {
                let read = stream.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..read]);
            }
            return (header, String::from_utf8_lossy(&body).into_owned());
        }
    }
    (String::from_utf8_lossy(&buffer).into_owned(), String::new())
}

async fn send_json(stream: &mut TcpStream, status: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();
}

fn config(token_url: String) -> OAuth2Config {
    OAuth2Config {
        provider_id: "custom".to_owned(),
        auth_url: "https://example.com/auth".to_owned(),
        token_url,
        client_id: "client-123".to_owned(),
        client_secret: Some("top-secret".to_owned()),
        scopes: vec!["mail".to_owned()],
    }
}

#[tokio::test]
async fn exchange_code_and_refresh_over_loopback_http() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut first, _) = listener.accept().await.unwrap();
        let (header, body) = read_http_request(&mut first).await;
        assert!(header.starts_with("POST /token HTTP/1.1"), "{header}");
        assert!(header.contains("Content-Type: application/x-www-form-urlencoded"));
        assert!(body.contains("grant_type=authorization_code"));
        assert!(body.contains("code=the-code"));
        assert!(body.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A1234%2Fcallback"));
        assert!(body.contains("code_verifier=the-verifier"));
        assert!(body.contains("client_id=client-123"));
        assert!(body.contains("client_secret=top-secret"));
        send_json(
            &mut first,
            "200 OK",
            r#"{"access_token":"access-1","refresh_token":"refresh-1","expires_in":3600}"#,
        )
        .await;

        let (mut second, _) = listener.accept().await.unwrap();
        let (_header, body) = read_http_request(&mut second).await;
        assert!(body.contains("grant_type=refresh_token"));
        assert!(body.contains("refresh_token=refresh-1"));
        assert!(body.contains("client_id=client-123"));
        assert!(body.contains("client_secret=top-secret"));
        send_json(
            &mut second,
            "200 OK",
            r#"{"access_token":"access-2","expires_in":1800}"#,
        )
        .await;
    });

    let cfg = config(format!("http://127.0.0.1:{port}/token"));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let credentials = OAuth2Client::exchange_code(
        &cfg,
        "the-code",
        "http://127.0.0.1:1234/callback",
        "the-verifier",
    )
    .await
    .unwrap();
    match credentials {
        AccountCredentials::OAuth2 {
            access_token,
            refresh_token,
            expires_at_epoch,
        } => {
            assert_eq!(access_token, "access-1");
            assert_eq!(refresh_token.as_deref(), Some("refresh-1"));
            assert!(expires_at_epoch.unwrap() >= now + 3500);
        }
        other => panic!("expected OAuth2 credentials, got {other:?}"),
    }

    let refreshed = OAuth2Client::refresh_access_token(&cfg, "refresh-1")
        .await
        .unwrap();
    match refreshed {
        AccountCredentials::OAuth2 {
            access_token,
            refresh_token,
            expires_at_epoch,
        } => {
            assert_eq!(access_token, "access-2");
            assert_eq!(refresh_token.as_deref(), Some("refresh-1"));
            assert!(expires_at_epoch.unwrap() >= now + 1700);
        }
        other => panic!("expected OAuth2 credentials, got {other:?}"),
    }
    server.await.unwrap();
}

#[tokio::test]
async fn exchange_code_with_identity_decodes_id_token_email_and_name() {
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    let google_payload = URL_SAFE_NO_PAD.encode(
        r#"{"email":"alice@gmail.com","name":"Alice Lin"}"#,
    );
    let google_jwt = format!("eyJhbGciOiJSUzI1NiJ9.{google_payload}.sig");
    let ms_payload = URL_SAFE_NO_PAD.encode(
        r#"{"preferred_username":"bob@outlook.com","name":"Bob"}"#,
    );
    let ms_jwt = format!("eyJhbGciOiJSUzI1NiJ9.{ms_payload}.sig");

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut first, _) = listener.accept().await.unwrap();
        let _ = read_http_request(&mut first).await;
        send_json(
            &mut first,
            "200 OK",
            &format!(r#"{{"access_token":"a1","expires_in":3600,"id_token":"{google_jwt}"}}"#),
        )
        .await;

        let (mut second, _) = listener.accept().await.unwrap();
        let _ = read_http_request(&mut second).await;
        send_json(
            &mut second,
            "200 OK",
            &format!(r#"{{"access_token":"a2","expires_in":3600,"id_token":"{ms_jwt}"}}"#),
        )
        .await;
    });

    let cfg = config(format!("http://127.0.0.1:{port}/token"));
    let google = OAuth2Client::exchange_code_with_identity(
        &cfg,
        "code-1",
        "http://127.0.0.1:1234/callback",
        "verifier-1",
    )
    .await
    .unwrap();
    assert_eq!(google.identity.email.as_deref(), Some("alice@gmail.com"));
    assert_eq!(google.identity.name.as_deref(), Some("Alice Lin"));

    let ms = OAuth2Client::exchange_code_with_identity(
        &cfg,
        "code-2",
        "http://localhost:1234/callback",
        "verifier-2",
    )
    .await
    .unwrap();
    assert_eq!(ms.identity.email.as_deref(), Some("bob@outlook.com"));
    assert_eq!(ms.identity.name.as_deref(), Some("Bob"));
    server.await.unwrap();
}

#[tokio::test]
async fn exchange_code_surfaces_token_endpoint_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (_header, _body) = read_http_request(&mut stream).await;
        send_json(
            &mut stream,
            "400 Bad Request",
            r#"{"error":"invalid_grant","error_description":"code expired"}"#,
        )
        .await;
    });

    let cfg = config(format!("http://127.0.0.1:{port}/token"));
    let result = OAuth2Client::exchange_code(&cfg, "bad", "http://127.0.0.1/cb", "verifier").await;
    match result {
        Err(ProtoError::OAuth(message)) => {
            assert!(message.contains("invalid_grant"));
            assert!(message.contains("code expired"));
        }
        other => panic!("expected OAuth error, got {other:?}"),
    }
    server.await.unwrap();
}

#[tokio::test]
async fn token_endpoint_chunked_response_is_decoded() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (_header, _body) = read_http_request(&mut stream).await;
        let body = r#"{"access_token":"chunked-token","expires_in":60}"#;
        let split = body.len() / 2;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{}\r\n{:x}\r\n{}\r\n0\r\n\r\n",
            split,
            &body[..split],
            body.len() - split,
            &body[split..]
        );
        stream.write_all(response.as_bytes()).await.unwrap();
        stream.flush().await.unwrap();
    });

    let cfg = config(format!("http://127.0.0.1:{port}/token"));
    let result = OAuth2Client::exchange_code(&cfg, "code", "http://127.0.0.1/cb", "verifier").await;
    match result {
        Ok(AccountCredentials::OAuth2 { access_token, .. }) => {
            assert_eq!(access_token, "chunked-token");
        }
        other => panic!("expected chunked token response, got {other:?}"),
    }
    server.await.unwrap();
}

 #[tokio::test]
 async fn microsoft_token_exchange_and_refresh_include_scope() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let expected_scope = "openid offline_access https://outlook.office.com/IMAP.AccessAsUser.All https://graph.microsoft.com/Mail.Read";
    let server = tokio::spawn(async move {
        let (mut first, _) = listener.accept().await.unwrap();
        let (header, body) = read_http_request(&mut first).await;
        assert!(header.starts_with("POST /token HTTP/1.1"), "{header}");
        assert!(
            url::form_urlencoded::parse(body.as_bytes()).any(|(key, value)| {
                key == "scope" && value == expected_scope
            }),
            "authorization code exchange missing scope: {body}"
        );
        send_json(
            &mut first,
            "200 OK",
            r#"{"access_token":"access-1","refresh_token":"refresh-1","expires_in":"3600"}"#,
        )
        .await;

        let (mut second, _) = listener.accept().await.unwrap();
        let (header, body) = read_http_request(&mut second).await;
        assert!(header.starts_with("POST /token HTTP/1.1"), "{header}");
        assert!(
            url::form_urlencoded::parse(body.as_bytes()).any(|(key, value)| {
                key == "scope" && value == expected_scope
            }),
            "refresh token request missing scope: {body}"
        );
        send_json(
            &mut second,
            "200 OK",
            r#"{"access_token":"access-2","expires_in":"3600"}"#,
        )
        .await;
    });

    let mut cfg = config(format!("http://127.0.0.1:{port}/token"));
    cfg.auth_url = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize".to_owned();
    cfg.scopes = vec![
        "openid".to_owned(),
        "offline_access".to_owned(),
        "https://outlook.office.com/IMAP.AccessAsUser.All".to_owned(),
        "https://graph.microsoft.com/Mail.Read".to_owned(),
    ];
    let credentials = OAuth2Client::exchange_code(
        &cfg,
        "the-code",
        "http://localhost:1234/callback",
        "the-verifier",
    )
    .await
    .unwrap();
    assert!(matches!(credentials, AccountCredentials::OAuth2 { .. }));
    assert!(OAuth2Client::refresh_access_token(&cfg, "refresh-1")
        .await
        .is_ok());
    server.await.unwrap();
}

#[test]
fn open_system_browser_rejects_non_http_urls() {
    assert!(matches!(
        OAuth2Client::open_system_browser("javascript:alert(1)"),
        Err(ProtoError::OAuth(_))
    ));
    assert!(matches!(
        OAuth2Client::open_system_browser("file:///etc/passwd"),
        Err(ProtoError::OAuth(_))
    ));
}
