#![allow(dead_code)]
#![forbid(unsafe_code)]

#[path = "../src/sync_auth.rs"]
mod sync_auth;
#[path = "../src/sync_worker.rs"]
mod sync_worker;

use hato_domain::{
    Account, AccountId, AccountServerConfig, AuthMethod, ImapConfig, OAuth2Config, ProtocolKind,
    ProviderPresetId, SmtpConfig, TlsMode,
};
use hato_domain::OAuthSyncPreference;
use sync_worker::{SyncTransport, send_transport_order, sync_transport_order};

fn oauth_account(scopes: &[&str], provider: &str) -> Account {
    Account {
        id: AccountId::from("acc-oauth"),
        display_name: "OAuth User".to_owned(),
        email: "user@example.com".to_owned(),
        protocol: ProtocolKind::ImapSmtp,
        signature: String::new(),
        server: Some(AccountServerConfig {
            username: "user@example.com".to_owned(),
            imap: ImapConfig {
                host: if provider == "gmail" { "imap.gmail.com" } else { "outlook.office365.com" }
                    .to_owned(),
                port: 993,
                tls: TlsMode::ImplicitTls,
            },
            smtp: SmtpConfig {
                host: if provider == "gmail" { "smtp.gmail.com" } else { "smtp.office365.com" }
                    .to_owned(),
                port: if provider == "gmail" { 465 } else { 587 },
                tls: if provider == "gmail" { TlsMode::ImplicitTls } else { TlsMode::StartTls },
            },
            auth: AuthMethod::OAuth2(OAuth2Config {
                provider_id: ProviderPresetId::Custom.as_str().to_owned(),
                auth_url: if provider == "gmail" {
                    "https://accounts.google.com/o/oauth2/v2/auth"
                } else {
                    "https://login.microsoftonline.com/common/oauth2/v2.0/authorize"
                }
                .to_owned(),
                token_url: "https://example.test/token".to_owned(),
                client_id: "client-id".to_owned(),
                client_secret: None,
                scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
            }),
        }),
    }
}

#[test]
fn http_capable_oauth_accounts_honor_the_preference_and_fallback() {
    let gmail = oauth_account(&["https://mail.google.com/"], "gmail");
    for preference in [OAuthSyncPreference::Auto, OAuthSyncPreference::Http] {
        assert_eq!(
            sync_transport_order(&gmail, preference),
            vec![SyncTransport::Http, SyncTransport::Imap]
        );
        assert_eq!(
            send_transport_order(&gmail, preference),
            vec![SyncTransport::Http, SyncTransport::Imap]
        );
    }
    assert_eq!(
        sync_transport_order(&gmail, OAuthSyncPreference::ImapSmtp),
        vec![SyncTransport::Imap, SyncTransport::Http]
    );
    assert_eq!(
        send_transport_order(&gmail, OAuthSyncPreference::ImapSmtp),
        vec![SyncTransport::Imap, SyncTransport::Http]
    );
}

#[test]
fn graph_only_builtin_folders_reach_the_http_account_instead_of_being_rejected_as_non_inbox() {
    use hato_domain::{Folder, FolderId, FolderKind};
    use hato_secret::{MemorySecretStore, SecretStore};
    use std::sync::Arc;

    let account = oauth_account(&["https://graph.microsoft.com/Mail.Read"], "outlook");
    let secret: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::new());
    let mut worker = sync_worker::SyncWorker::new(secret).unwrap();
    for kind in [FolderKind::Trash, FolderKind::Archive, FolderKind::Sent, FolderKind::Drafts, FolderKind::Junk] {
        let folder = Folder {
            id: FolderId::from(kind.as_str()), account_id: Some(account.id.clone()),
            name: "本地化显示名".into(), kind, unread_count: 0,
        };
        worker.sync_folder(account.clone(), folder, vec![], vec![], OAuthSyncPreference::Auto);
    }
    let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    let events = rt.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            let mut events = Vec::new();
            while events.len() < 5 {
                events.extend(worker.drain_events());
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
            events
        }).await.unwrap()
    });
    for event in events {
        let sync_worker::SyncEvent::SyncFailed { message, .. } = event else { panic!("{event:?}") };
        assert!(message.contains("未找到账户凭据"), "{message}");
    }
}

#[test]
fn missing_oauth_scopes_password_accounts_and_providers_without_http_stay_on_imap() {
    let gmail_without_api = oauth_account(&["openid", "email"], "gmail");
    assert_eq!(
        sync_transport_order(&gmail_without_api, OAuthSyncPreference::Http),
        vec![SyncTransport::Imap]
    );
    let outlook_without_graph = oauth_account(
        &[
            "openid",
            "offline_access",
            "https://outlook.office.com/IMAP.AccessAsUser.All",
            "https://outlook.office.com/SMTP.Send",
        ],
        "outlook",
    );
    assert_eq!(
        sync_transport_order(&outlook_without_graph, OAuthSyncPreference::Auto),
        vec![SyncTransport::Imap]
    );
    let outlook_with_graph = oauth_account(
        &[
            "https://graph.microsoft.com/Mail.Read",
            "https://graph.microsoft.com/Mail.Send",
        ],
        "outlook",
    );
    assert_eq!(
        sync_transport_order(&outlook_with_graph, OAuthSyncPreference::Auto),
        vec![SyncTransport::Http]
    );
    assert_eq!(
        send_transport_order(&outlook_with_graph, OAuthSyncPreference::Http),
        vec![SyncTransport::Http]
    );
    let outlook_both = oauth_account(
        &[
            "https://outlook.office.com/IMAP.AccessAsUser.All",
            "https://outlook.office.com/SMTP.Send",
            "https://graph.microsoft.com/Mail.Read",
            "https://graph.microsoft.com/Mail.Send",
        ],
        "outlook",
    );
    assert_eq!(
        sync_transport_order(&outlook_both, OAuthSyncPreference::ImapSmtp),
        vec![SyncTransport::Imap, SyncTransport::Http]
    );
    let password = Account {
        server: Some(AccountServerConfig {
            username: "user@example.com".to_owned(),
            imap: ImapConfig::default(),
            smtp: SmtpConfig::default(),
            auth: AuthMethod::Password,
        }),
        ..oauth_account(&[], "gmail")
    };
    assert_eq!(
        sync_transport_order(&password, OAuthSyncPreference::Http),
        vec![SyncTransport::Imap]
    );
    let local = Account { server: None, ..oauth_account(&[], "gmail") };
    assert!(sync_transport_order(&local, OAuthSyncPreference::Auto).is_empty());
}
