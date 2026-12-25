#![forbid(unsafe_code)]

use hato_domain::*;

fn oauth2() -> OAuth2Config {
    OAuth2Config {
        provider_id: "gmail".to_owned(),
        auth_url: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
        token_url: "https://oauth2.googleapis.com/token".to_owned(),
        client_id: "client-123".to_owned(),
        client_secret: Some("secret".to_owned()),
        scopes: vec!["openid".to_owned(), "mail".to_owned()],
    }
}

fn server() -> AccountServerConfig {
    AccountServerConfig {
        username: "aoi@example.org".to_owned(),
        imap: ImapConfig {
            host: "imap.example.org".to_owned(),
            port: 993,
            tls: TlsMode::ImplicitTls,
        },
        smtp: SmtpConfig {
            host: "smtp.example.org".to_owned(),
            port: 587,
            tls: TlsMode::StartTls,
        },
        auth: AuthMethod::OAuth2(oauth2()),
    }
}

#[test]
fn tls_mode_and_defaults() {
    assert_eq!(TlsMode::default(), TlsMode::ImplicitTls);
    assert_eq!(TlsMode::ImplicitTls.to_string(), "implicit_tls");
    assert_eq!(TlsMode::StartTls.as_str(), "start_tls");
    assert!(TlsMode::ImplicitTls.is_implicit() && !TlsMode::StartTls.is_implicit());
    let imap = ImapConfig::default();
    assert_eq!((imap.port, imap.tls), (993, TlsMode::ImplicitTls));
    let smtp = SmtpConfig::default();
    assert_eq!((smtp.port, smtp.tls), (465, TlsMode::ImplicitTls));
    assert_eq!(ProviderPresetId::default(), ProviderPresetId::Custom);
    assert_eq!(AuthMethod::default(), AuthMethod::Password);
    assert_eq!(SyncState::default(), SyncState::Idle);
    assert!(ProviderPresetId::Custom.is_custom());
    assert_eq!(ProviderPresetId::QqMail.as_str(), "qq_mail");
    assert_eq!(ProviderPresetId::ALL.len(), 7);
}

#[test]
fn oauth2_and_auth_validation() {
    let cfg = oauth2();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.scope_string(), "openid mail");
    let mut bad = cfg.clone();
    bad.provider_id = " ".to_owned();
    assert_eq!(
        bad.validate(),
        Err(DomainError::EmptyField {
            field: "oauth2.provider_id"
        })
    );
    let mut bad = cfg.clone();
    bad.auth_url = "ftp://example.org".to_owned();
    assert!(matches!(bad.validate(), Err(DomainError::InvalidSettings(_))));
    let mut bad = cfg.clone();
    bad.token_url = String::new();
    assert_eq!(
        bad.validate(),
        Err(DomainError::EmptyField {
            field: "oauth2.token_url"
        })
    );
    let mut bad = cfg.clone();
    bad.client_id = " ".to_owned();
    assert_eq!(
        bad.validate(),
        Err(DomainError::EmptyField {
            field: "oauth2.client_id"
        })
    );
    let mut bad = cfg;
    bad.scopes.push(" ".to_owned());
    assert!(matches!(bad.validate(), Err(DomainError::InvalidSettings(_))));
    assert!(AuthMethod::OAuth2(oauth2()).is_oauth2());
    assert!(!AuthMethod::Password.is_oauth2());
    assert!(AuthMethod::Password.validate().is_ok());
}

#[test]
fn server_config_validation() {
    let cfg = server();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.clone().imap.validate(), Ok(()));
    assert_eq!(cfg.clone().smtp.validate(), Ok(()));
    let mut bad = cfg.clone();
    bad.username = " ".to_owned();
    assert_eq!(
        bad.validate(),
        Err(DomainError::EmptyField {
            field: "server.username"
        })
    );
    let mut bad = cfg.clone();
    bad.imap.host = " ".to_owned();
    assert_eq!(
        bad.validate(),
        Err(DomainError::EmptyField {
            field: "imap.host"
        })
    );
    let mut bad = cfg.clone();
    bad.imap.port = 0;
    assert!(matches!(bad.validate(), Err(DomainError::InvalidSettings(_))));
    let mut bad = cfg.clone();
    bad.smtp.host = "bad host".to_owned();
    assert!(matches!(bad.validate(), Err(DomainError::InvalidSettings(_))));
    let mut bad = cfg;
    bad.auth = AuthMethod::OAuth2(OAuth2Config::default());
    assert!(bad.validate().is_err());
}

#[test]
fn serde_round_trip_and_account_default_server() {
    let cfg = server();
    let json = serde_json::to_string(&cfg).unwrap();
    let decoded: AccountServerConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, cfg);
    let sync = SyncState::Syncing {
        detail: "INBOX".to_owned(),
    };
    let decoded: SyncState = serde_json::from_str(&serde_json::to_string(&sync).unwrap()).unwrap();
    assert_eq!(decoded, sync);
    assert!(SyncState::Connecting.is_busy() && !SyncState::Idle.is_busy());
    assert!(SyncState::Error("x".to_owned()).is_error());
    let legacy = r#"{
        "id": "acc-1",
        "display_name": "Aoi",
        "email": "aoi@example.org",
        "protocol": "imap_smtp",
        "signature": ""
    }"#;
    let account: Account = serde_json::from_str(legacy).unwrap();
    assert_eq!(account.server, None);
    let with_server = Account {
        server: Some(cfg.clone()),
        ..account
    };
    assert!(with_server.validate().is_ok());
    let encoded = serde_json::to_string(&with_server).unwrap();
    let decoded: Account = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded.server, Some(cfg));
}
