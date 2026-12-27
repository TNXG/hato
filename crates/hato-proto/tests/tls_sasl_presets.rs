#![forbid(unsafe_code)]

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hato_domain::{AuthMethod, ImapConfig, ProviderPresetId, TlsMode};
use hato_proto::{
    ImapTlsClient, ProtoError, ProviderPreset, client_config_with_webpki, encode_auth_plain,
    encode_xoauth2,
};
use hato_secret::AccountCredentials;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::time::timeout;

#[test]
fn presets_expose_real_provider_endpoints() {
    let presets = ProviderPreset::all();
    assert_eq!(presets.len(), 7);
    for id in ProviderPresetId::ALL {
        let preset = ProviderPreset::for_id(id);
        assert_eq!(preset.id, id);
        assert!(!preset.display_name.is_empty());
        if id.is_custom() {
            assert!(preset.imap_host.is_empty());
            assert!(preset.smtp_host.is_empty());
            assert!(preset.oauth2.is_none());
            continue;
        }
        assert!(!preset.imap_host.is_empty());
        assert!(!preset.smtp_host.is_empty());
        assert!(preset.imap_port > 0);
        assert!(preset.smtp_port > 0);
        assert!(preset.oauth2.is_some());
    }

    let gmail = ProviderPreset::for_id(ProviderPresetId::Gmail);
    assert_eq!(gmail.imap_host, "imap.gmail.com");
    assert_eq!(gmail.imap_port, 993);
    assert_eq!(gmail.imap_tls, TlsMode::ImplicitTls);
    assert_eq!(gmail.smtp_host, "smtp.gmail.com");
    assert_eq!(gmail.smtp_port, 465);
    let gmail_oauth = gmail.oauth2.unwrap();
    assert_eq!(gmail_oauth.auth_url, "https://accounts.google.com/o/oauth2/v2/auth");
    assert_eq!(gmail_oauth.token_url, "https://oauth2.googleapis.com/token");

    let outlook = ProviderPreset::for_id(ProviderPresetId::Outlook);
    assert_eq!(outlook.imap_host, "outlook.office365.com");
    assert_eq!(outlook.smtp_host, "smtp.office365.com");
    assert_eq!(outlook.smtp_port, 587);
    assert_eq!(outlook.smtp_tls, TlsMode::StartTls);
    let outlook_scopes = outlook.oauth2.unwrap().scopes;
    assert!(outlook_scopes.contains(&"https://graph.microsoft.com/Mail.ReadWrite"));
    assert!(outlook_scopes.contains(&"https://graph.microsoft.com/Mail.Send"));

    let fastmail = ProviderPreset::for_id(ProviderPresetId::Fastmail);
    assert_eq!(fastmail.imap_host, "imap.fastmail.com");
    assert_eq!(fastmail.smtp_host, "smtp.fastmail.com");
    assert_eq!(fastmail.oauth2.unwrap().token_url, "https://api.fastmail.com/oauth/token");

    let icloud = ProviderPreset::for_id(ProviderPresetId::ICloud);
    assert_eq!(icloud.imap_host, "imap.mail.me.com");
    assert_eq!(icloud.smtp_host, "smtp.mail.me.com");

    let qq = ProviderPreset::for_id(ProviderPresetId::QqMail);
    assert_eq!(qq.display_name, "QQ 邮箱");
    assert_eq!(qq.imap_host, "imap.qq.com");
    assert_eq!(qq.smtp_host, "smtp.qq.com");

    let netease = ProviderPreset::for_id(ProviderPresetId::Netease163);
    assert_eq!(netease.display_name, "163 邮箱");
    assert_eq!(netease.imap_host, "imap.163.com");
    assert_eq!(netease.smtp_host, "smtp.163.com");
    assert_eq!(
        netease.oauth2.unwrap().token_url,
        "https://reg.163.com/open/oauth2/token.do"
    );
}

#[test]
fn preset_builders_produce_valid_configs() {
    let preset = ProviderPreset::for_id(ProviderPresetId::Gmail);
    let oauth = preset
        .oauth2_config("client-id", Some("client-secret".to_owned()))
        .unwrap();
    assert_eq!(oauth.provider_id, "gmail");
    assert_eq!(oauth.client_id, "client-id");
    assert_eq!(oauth.client_secret.as_deref(), Some("client-secret"));
    assert!(oauth.scopes.contains(&"https://mail.google.com/".to_owned()));
    let server = preset.server_config("alice@gmail.com", AuthMethod::OAuth2(oauth));
    assert_eq!(server.username, "alice@gmail.com");
    assert_eq!(server.imap.port, 993);
    assert_eq!(server.smtp.port, 465);
    assert!(server.validate().is_ok());

    let custom = ProviderPreset::for_id(ProviderPresetId::Custom);
    assert!(custom.oauth2_config("id", None).is_none());
    assert!(custom.imap_config().host.is_empty());
}

#[test]
fn sasl_encoders_match_rfc_payloads() {
    let xoauth = encode_xoauth2("alice@gmail.com", "token-123");
    let decoded = STANDARD.decode(xoauth).unwrap();
    assert_eq!(
        decoded,
        b"user=alice@gmail.com\x01auth=Bearer token-123\x01\x01".to_vec()
    );

    let plain = encode_auth_plain("alice@example.com", "app-password");
    let decoded = STANDARD.decode(plain).unwrap();
    assert_eq!(decoded, b"\0alice@example.com\0app-password".to_vec());
}

#[test]
fn webpki_config_builds_without_panicking() {
    let config = client_config_with_webpki();
    assert!(!config.alpn_protocols.iter().any(|proto| proto.is_empty()));
}

#[tokio::test]
async fn handshake_eof_identifies_the_endpoint() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut tcp, _) = listener.accept().await.unwrap();
        let mut client_hello_byte = [0];
        tcp.read_exact(&mut client_hello_byte).await.unwrap();
        // Send FIN without a TLS response and drain the rest of the ClientHello.
        tcp.shutdown().await.unwrap();
        tokio::io::copy(&mut tcp, &mut tokio::io::sink()).await.unwrap();
    });
    let cfg = ImapConfig { host: "127.0.0.1".into(), port, tls: TlsMode::ImplicitTls };
    let result = timeout(
        Duration::from_secs(2),
        ImapTlsClient::test_connection(&cfg, "test@example.invalid", &AccountCredentials::Password("unused".into())),
    )
    .await
    .expect("handshake did not terminate");
    let Err(ProtoError::Tls(message)) = result else {
        panic!("expected a TLS handshake failure");
    };
    assert!(message.contains(&format!("127.0.0.1:{port}")), "{message}");
    assert!(
        message.contains("closed before the TLS handshake completed"),
        "{message}"
    );
    server.await.unwrap();
}
