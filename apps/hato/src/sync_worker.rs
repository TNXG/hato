#![forbid(unsafe_code)]
//! Background tokio runtime for login, folder and read-state sync, and mail submission.

#[path = "sync_worker/read_state.rs"]
mod read_state;

use std::collections::HashMap;
use std::sync::Arc;

use hato_domain::{
    Account, AccountId, AccountServerConfig, AuthMethod, Draft, Folder, FolderId, FolderKind,
    OAuthSyncPreference,
};
use hato_proto::{
    DeltaBatch, HttpMailClient, HttpMailProvider, ImapMailbox, ImapTlsClient, SmtpTlsClient,
    SyncCursor,
};
use hato_secret::{AccountCredentials, SecretError, SecretStore};
use hato_store::PendingReadChange;
use hato_ui::OnboardingSubmission;
use tokio::runtime::Runtime;
use tokio::sync::{Mutex, mpsc};
use tokio::task::AbortHandle;

use crate::sync_auth::{resolve_credentials, run_oauth2_login, run_password_login};

/// Result of a background operation, drained on the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncEvent {
    /// OAuth2 authorization page is ready for the browser.
    OAuthUrlReady(String),
    /// Login finished and the account can be saved locally.
    LoginSucceeded { account: Account },
    /// Login failed with a human-readable reason.
    LoginFailed(String),
    /// A mailbox sync produced a delta batch and optional discovered folders.
    SyncCompleted {
        account_id: AccountId,
        folder_name: String,
        folder_id: FolderId,
        folders: Vec<Folder>,
        batch: DeltaBatch,
    },
    /// Sync failed for an account.
    SyncFailed {
        account_id: AccountId,
        message: String,
    },
    /// A read-state batch ended; unconfirmed changes stay in the outbox.
    ReadPushFinished {
        confirmed: Vec<(i64, bool)>,
        error: Option<String>,
    },
    /// Submission succeeded and the sent copy can be stored.
    SendSucceeded { draft: Draft, raw_len: usize },
    /// Submission failed.
    SendFailed(String),
}

/// Transport selected for one sync/send attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncTransport {
    Http,
    Imap,
}

impl SyncTransport {
    const fn label(self) -> &'static str {
        match self {
            Self::Http => "HTTP API",
            Self::Imap => "IMAP/SMTP",
        }
    }
}

/// Ordered transports for syncing `account` under the user's preference.
pub fn sync_transport_order(
    account: &Account,
    preference: OAuthSyncPreference,
) -> Vec<SyncTransport> {
    transport_order(account, preference, false)
}

/// Ordered transports for submitting mail for `account`.
pub fn send_transport_order(
    account: &Account,
    preference: OAuthSyncPreference,
) -> Vec<SyncTransport> {
    transport_order(account, preference, true)
}

fn transport_order(
    account: &Account,
    preference: OAuthSyncPreference,
    sending: bool,
) -> Vec<SyncTransport> {
    let Some(server) = account.server.as_ref() else {
        return Vec::new();
    };
    let http_available = http_provider(server, sending).is_some();
    let imap_available = imap_available(server, sending);
    if !http_available {
        return vec![SyncTransport::Imap];
    }
    if !imap_available {
        return vec![SyncTransport::Http];
    }
    match preference {
        OAuthSyncPreference::ImapSmtp => vec![SyncTransport::Imap, SyncTransport::Http],
        OAuthSyncPreference::Auto | OAuthSyncPreference::Http => {
            vec![SyncTransport::Http, SyncTransport::Imap]
        }
    }
}

fn imap_available(server: &AccountServerConfig, sending: bool) -> bool {
    let AuthMethod::OAuth2(cfg) = &server.auth else {
        return true;
    };
    if HttpMailProvider::for_server(server) != Some(HttpMailProvider::MicrosoftGraph) {
        return true;
    }
    // Microsoft Entra resource scopes cannot be mixed in one token request:
    // Graph-scoped Outlook tokens cannot authenticate IMAP/SMTP.
    let required = if sending {
        "https://outlook.office.com/SMTP.Send"
    } else {
        "https://outlook.office.com/IMAP.AccessAsUser.All"
    };
    cfg.scopes.iter().any(|scope| scope == required)
}

fn http_provider(
    server: &AccountServerConfig,
    sending: bool,
) -> Option<HttpMailProvider> {
    let provider = HttpMailProvider::for_server(server)?;
    let allowed = if sending {
        provider.has_send_scope(server)
    } else {
        provider.has_sync_scope(server)
    };
    allowed.then_some(provider)
}

/// Owns the tokio runtime, credential store, and event channel.
pub struct SyncWorker {
    runtime: Runtime,
    secret: Arc<dyn SecretStore>,
    sender: mpsc::Sender<SyncEvent>,
    receiver: mpsc::Receiver<SyncEvent>,
    oauth_abort: Option<AbortHandle>,
    mailbox_ops: HashMap<AccountId, Arc<Mutex<()>>>,
}

impl SyncWorker {
    /// Start a multi-threaded runtime and an empty event channel.
    pub fn new(secret: Arc<dyn SecretStore>) -> Result<Self, std::io::Error> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("hato-sync")
            .enable_all()
            .build()?;
        let (sender, receiver) = mpsc::channel(64);
        Ok(Self {
            runtime,
            secret,
            sender,
            receiver,
            oauth_abort: None,
            mailbox_ops: HashMap::new(),
        })
    }

    /// Run password/app-password IMAP + SMTP connection checks off the UI thread.
    pub fn start_password_login(&mut self, submission: OnboardingSubmission) {
        let sender = self.sender.clone();
        let secret = Arc::clone(&self.secret);
        self.runtime.spawn(async move {
            let event = match run_password_login(submission, &secret).await {
                Ok(account) => SyncEvent::LoginSucceeded { account },
                Err(message) => SyncEvent::LoginFailed(message),
            };
            let _ = sender.send(event).await;
        });
    }

    /// Start an OAuth2 loopback browser flow; replaces any pending flow.
    pub fn start_oauth2_login(
        &mut self,
        submission: OnboardingSubmission,
        preference: OAuthSyncPreference,
    ) {
        self.cancel_oauth2();
        let sender = self.sender.clone();
        let event_sender = self.sender.clone();
        let secret = Arc::clone(&self.secret);
        let handle = self.runtime.spawn(async move {
            let event = match run_oauth2_login(submission, &secret, sender, preference).await {
                Ok(account) => SyncEvent::LoginSucceeded { account },
                Err(message) => SyncEvent::LoginFailed(message),
            };
            let _ = event_sender.send(event).await;
        });
        self.oauth_abort = Some(handle.abort_handle());
    }

    /// Abort a pending OAuth2 flow, if any.
    pub fn cancel_oauth2(&mut self) {
        if let Some(handle) = self.oauth_abort.take() {
            handle.abort();
        }
    }

    /// Synchronize one mailbox for `account` off the UI thread.
    pub fn sync_folder(
        &mut self,
        account: Account,
        folder: Folder,
        folders: Vec<Folder>,
        cursors: Vec<(String, SyncCursor)>,
        preference: OAuthSyncPreference,
    ) {
        let sender = self.sender.clone();
        let secret = Arc::clone(&self.secret);
        let mailbox_ops = self.mailbox_gate(&account.id);
        self.runtime.spawn(async move {
            let _guard = mailbox_ops.lock().await;
            let account_id = account.id.clone();
            let event = match run_sync(
                &account,
                &secret,
                folder,
                folders,
                cursors,
                preference,
            )
            .await
            {
                Ok(outcome) => SyncEvent::SyncCompleted {
                    account_id,
                    folder_name: outcome.folder_name,
                    folder_id: outcome.folder_id,
                    folders: outcome.folders,
                    batch: outcome.batch,
                },
                Err(message) => SyncEvent::SyncFailed {
                    account_id,
                    message,
                },
            };
            let _ = sender.send(event).await;
        });
    }

    /// Write one account's pending read changes before a newer mailbox result can apply.
    pub fn push_read_changes(&mut self, account: Account, changes: Vec<PendingReadChange>) {
        let sender = self.sender.clone();
        let secret = Arc::clone(&self.secret);
        let mailbox_ops = self.mailbox_gate(&account.id);
        self.runtime.spawn(async move {
            let _guard = mailbox_ops.lock().await;
            let (confirmed, error) = read_state::push(&account, &secret, &changes).await;
            let _ = sender.send(SyncEvent::ReadPushFinished { confirmed, error }).await;
        });
    }

    fn mailbox_gate(&mut self, account: &AccountId) -> Arc<Mutex<()>> {
        Arc::clone(self.mailbox_ops.entry(account.clone()).or_default())
    }

    /// Submit `raw_rfc5322` through the preferred remote transport off the UI thread.
    pub fn send_smtp(
        &mut self,
        account: Account,
        draft: Draft,
        from_email: String,
        recipients: Vec<String>,
        raw_rfc5322: String,
        preference: OAuthSyncPreference,
    ) {
        let sender = self.sender.clone();
        let secret = Arc::clone(&self.secret);
        self.runtime.spawn(async move {
            let raw_len = raw_rfc5322.len();
            let event = match run_send(
                &account,
                &secret,
                &draft,
                &from_email,
                &recipients,
                &raw_rfc5322,
                preference,
            )
            .await
            {
                Ok(()) => SyncEvent::SendSucceeded { draft, raw_len },
                Err(message) => SyncEvent::SendFailed(message),
            };
            let _ = sender.send(event).await;
        });
    }

    /// Delete stored credentials for `account_id`.
    pub fn delete_credentials(&self, account_id: &AccountId) -> Result<(), SecretError> {
        self.secret.delete(account_id)
    }

    /// Drain queued events without blocking.
    pub fn drain_events(&mut self) -> Vec<SyncEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.receiver.try_recv() {
            events.push(event);
        }
        events
    }

    /// Queue an event locally; used by tests to exercise UI event handling.
    #[allow(dead_code)]
    pub fn queue_event(&self, event: SyncEvent) {
        let _ = self.sender.try_send(event);
    }

    /// Borrow the credential store backing this worker.
    #[allow(dead_code)]
    pub fn secret_store(&self) -> Arc<dyn SecretStore> {
        Arc::clone(&self.secret)
    }
}

struct SyncOutcome {
    folder_name: String,
    folder_id: FolderId,
    folders: Vec<Folder>,
    batch: DeltaBatch,
}

async fn run_sync(
    account: &Account,
    secret: &Arc<dyn SecretStore>,
    folder: Folder,
    folders: Vec<Folder>,
    cursors: Vec<(String, SyncCursor)>,
    preference: OAuthSyncPreference,
) -> Result<SyncOutcome, String> {
    let order = sync_transport_order(account, preference);
    if order.is_empty() {
        return Err("账户未配置 IMAP/SMTP 服务器".to_owned());
    }
    let mut errors = Vec::new();
    for transport in order {
        let result = match transport {
            SyncTransport::Http => {
                run_http_sync(account, secret, &folder, &folders).await
            }
            SyncTransport::Imap => {
                run_imap_sync(account, secret, folder.clone(), folders.clone(), &cursors).await
            }
        };
        match result {
            Ok(outcome) => return Ok(outcome),
            Err(message) => errors.push(format!("{}：{message}", transport.label())),
        }
    }
    Err(errors.join("；"))
}

async fn run_imap_sync(
    account: &Account,
    secret: &Arc<dyn SecretStore>,
    folder: Folder,
    folders: Vec<Folder>,
    cursors: &[(String, SyncCursor)],
) -> Result<SyncOutcome, String> {
    let server = account
        .server
        .as_ref()
        .ok_or_else(|| "账户未配置 IMAP/SMTP 服务器".to_owned())?;
    let creds = resolve_credentials(account, secret).await?;
    let mut client = ImapTlsClient::connect(&server.imap, &server.username, &creds)
        .await
        .map_err(|error| format!("IMAP 连接失败：{error}"))?;
    let mailboxes = client.list_mailbox_info().await
        .map_err(|error| format!("读取服务器文件夹失败：{error}"))?;
    let catalog = remote_folder_catalog(&account.id, &mailboxes, &folders);
    let wire_name = catalog.iter().find(|(_, candidate)| candidate.id == folder.id)
        .map(|(name, _)| name.clone());
    let Some(wire_name) = wire_name else {
        let _ = client.logout().await;
        return Err(format!("服务器上未找到文件夹：{}", folder.name));
    };
    let discovered = catalog.into_iter().map(|(_, folder)| folder).collect();
    let cursor = mailbox_cursor(cursors, &wire_name);
    let batch = client
        .sync_mailbox(&wire_name, &account.id, &folder.id, &cursor, 50)
        .await
        .map_err(|error| format!("同步邮箱失败：{error}"))?;
    client
        .logout()
        .await
        .map_err(|error| format!("IMAP 断开失败：{error}"))?;
    Ok(SyncOutcome {
        folder_name: wire_name,
        folder_id: folder.id,
        folders: discovered,
        batch,
    })
}

async fn run_http_sync(
    account: &Account,
    secret: &Arc<dyn SecretStore>,
    folder: &Folder,
    folders: &[Folder],
) -> Result<SyncOutcome, String> {
    let server = account
        .server
        .as_ref()
        .ok_or_else(|| "账户未配置 HTTP 邮件接口".to_owned())?;
    let provider = HttpMailProvider::for_server(server)
        .ok_or_else(|| "当前邮箱没有可用的 HTTP 接口".to_owned())?;
    let creds = resolve_credentials(account, secret).await?;
    let AccountCredentials::OAuth2 { access_token, .. } = creds else {
        return Err("HTTP 邮件接口需要 OAuth2 凭据".to_owned());
    };
    let batch = HttpMailClient::new(provider, access_token)
        .sync_folder(&account.id, &folder.id, folder.kind, 50)
        .await
        .map_err(|error| format!("{} 同步失败：{error}", provider.label()))?;
    let discovered = if folders.iter().any(|candidate| {
        candidate.account_id.as_ref() == Some(&account.id) && candidate.kind == FolderKind::Junk
    }) {
        Vec::new()
    } else {
        vec![Folder {
            id: FolderId::new(format!("{}-junk", account.id)),
            account_id: Some(account.id.clone()),
            name: "垃圾邮件".to_owned(),
            kind: FolderKind::Junk,
            unread_count: 0,
        }]
    };
    Ok(SyncOutcome {
        // Keep the HTTP snapshot marker separate from the IMAP mailbox's UID cursor.
        folder_name: format!("http:{}:{}", provider.as_str(), folder.kind),
        folder_id: folder.id.clone(),
        folders: discovered,
        batch,
    })
}

/// Exact mailbox cursor lookup: wire names are case-sensitive and never aliased.
pub fn mailbox_cursor(cursors: &[(String, SyncCursor)], mailbox: &str) -> SyncCursor {
    cursors
        .iter()
        .find(|(name, _)| name == mailbox)
        .map(|(_, cursor)| *cursor)
        .unwrap_or_default()
}

/// Merge selectable IMAP mailboxes with existing local folders.
///
/// Special-use flags map to Hato's system folders; unknown mailboxes become
/// custom folders with stable account-scoped ids. Non-selectable parents are
/// omitted so they never appear as empty destinations.
pub fn remote_folder_catalog(
    account_id: &AccountId,
    mailboxes: &[ImapMailbox],
    existing: &[Folder],
) -> Vec<(String, Folder)> {
    let roles = [
        (FolderKind::Inbox, "\\Inbox", "INBOX"),
        (FolderKind::Trash, "\\Trash", "Trash"),
        (FolderKind::Drafts, "\\Drafts", "Drafts"),
        (FolderKind::Sent, "\\Sent", "Sent"),
        (FolderKind::Archive, "\\Archive", "Archive"),
        (FolderKind::Junk, "\\Junk", "Junk"),
    ];
    let choices: Vec<_> = roles.iter().filter_map(|(kind, flag, fallback)| {
        let candidate = mailboxes.iter().position(|mailbox| mailbox.is_selectable()
            && (mailbox.has_flag(flag)
                || (*kind == FolderKind::Inbox && mailbox.name.eq_ignore_ascii_case("INBOX"))))
            .or_else(|| mailboxes.iter().position(|mailbox| mailbox.is_selectable()
                && (mailbox.name.eq_ignore_ascii_case(fallback)
                    || (*kind == FolderKind::Junk && ["Spam", "Junk Email"]
                        .iter().any(|name| mailbox.name.eq_ignore_ascii_case(name))))
                && !["\\Trash", "\\Drafts", "\\Sent", "\\Archive", "\\Junk", "\\Flagged", "\\All"]
                    .iter().any(|flag| mailbox.has_flag(flag))));
        candidate.map(|index| (index, *kind))
    }).collect();
    mailboxes.iter().enumerate().filter(|(_, mailbox)| mailbox.is_selectable())
        .map(|(index, mailbox)| {
            let kind = choices.iter().find(|(choice, _)| *choice == index)
                .map_or(FolderKind::Custom, |(_, kind)| *kind);
            let known = existing.iter().find(|folder| {
                folder.account_id.as_ref() == Some(account_id) && folder.kind == kind
                    && (kind != FolderKind::Custom || folder.name == mailbox.name)
            }).or_else(|| {
                // Older clients discovered \Junk as a custom folder. Keep its local mail and id.
                if kind != FolderKind::Junk {
                    return None;
                }
                existing.iter().find(|folder| {
                    folder.account_id.as_ref() == Some(account_id)
                        && folder.kind == FolderKind::Custom && folder.name == mailbox.name
                })
            });
            let id = known.map(|folder| folder.id.clone()).unwrap_or_else(|| {
                if kind == FolderKind::Custom {
                    FolderId::new(format!("imap-folder:{}:{}:{}", account_id.as_str().len(),
                        account_id.as_str(), mailbox.name))
                } else {
                    FolderId::new(format!("{}-{}", account_id.as_str(), kind.as_str()))
                }
            });
            (mailbox.name.clone(), Folder {
                id, account_id: Some(account_id.clone()), name: mailbox.name.clone(),
                kind, unread_count: 0,
            })
        }).collect()
}

async fn run_send(
    account: &Account,
    secret: &Arc<dyn SecretStore>,
    draft: &Draft,
    from_email: &str,
    recipients: &[String],
    raw_rfc5322: &str,
    preference: OAuthSyncPreference,
) -> Result<(), String> {
    let order = send_transport_order(account, preference);
    if order.is_empty() {
        return Err("账户未配置 SMTP 服务器".to_owned());
    }
    let mut errors = Vec::new();
    for transport in order {
        let result = match transport {
            SyncTransport::Http => run_http_send(account, secret, draft, raw_rfc5322).await,
            SyncTransport::Imap => {
                run_smtp(account, secret, from_email, recipients, raw_rfc5322).await
            }
        };
        match result {
            Ok(()) => return Ok(()),
            Err(message) => errors.push(format!("{}：{message}", transport.label())),
        }
    }
    Err(errors.join("；"))
}

async fn run_http_send(
    account: &Account,
    secret: &Arc<dyn SecretStore>,
    draft: &Draft,
    raw_rfc5322: &str,
) -> Result<(), String> {
    let server = account
        .server
        .as_ref()
        .ok_or_else(|| "账户未配置 HTTP 邮件接口".to_owned())?;
    let provider = HttpMailProvider::for_server(server)
        .ok_or_else(|| "当前邮箱没有可用的 HTTP 接口".to_owned())?;
    let creds = resolve_credentials(account, secret).await?;
    let AccountCredentials::OAuth2 { access_token, .. } = creds else {
        return Err("HTTP 邮件接口需要 OAuth2 凭据".to_owned());
    };
    HttpMailClient::new(provider, access_token)
        .send_message(draft, raw_rfc5322)
        .await
        .map(|_| ())
        .map_err(|error| format!("{} 发送失败：{error}", provider.label()))
}

async fn run_smtp(
    account: &Account,
    secret: &Arc<dyn SecretStore>,
    from_email: &str,
    recipients: &[String],
    raw_rfc5322: &str,
) -> Result<(), String> {
    let server = account
        .server
        .as_ref()
        .ok_or_else(|| "账户未配置 SMTP 服务器".to_owned())?;
    let creds = resolve_credentials(account, secret).await?;
    let mut client = SmtpTlsClient::connect(&server.smtp, &server.username, &creds)
        .await
        .map_err(|error| format!("SMTP 连接失败：{error}"))?;
    client
        .send_message(from_email, recipients, raw_rfc5322)
        .await
        .map_err(|error| format!("SMTP 发送失败：{error}"))?;
    client
        .quit()
        .await
        .map_err(|error| format!("SMTP 断开失败：{error}"))?;
    Ok(())
}
