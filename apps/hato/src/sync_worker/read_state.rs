use std::collections::HashMap;
use std::fmt::Display;
use std::sync::Arc;
use std::time::Duration;

use hato_domain::{Account, RemoteMessageRef};
use hato_proto::{HttpMailClient, HttpMailProvider, ImapTlsClient};
use hato_secret::{AccountCredentials, SecretStore};
use hato_store::PendingReadChange;

use crate::sync_auth::resolve_credentials;

const DEADLINE: Duration = Duration::from_secs(20);
const TIMEOUT: &str = "等待邮件服务器超时，刷新时重试";

type Confirmed = Vec<(i64, bool)>;

pub(super) async fn push(
    account: &Account,
    secret: &Arc<dyn SecretStore>,
    changes: &[PendingReadChange],
) -> (Confirmed, Option<String>) {
    let Some(server) = &account.server else {
        return (Vec::new(), Some("未配置邮箱服务器".to_owned()));
    };
    let credentials = match with_deadline(resolve_credentials(account, secret)).await {
        Ok(credentials) => credentials,
        Err(error) => return (Vec::new(), Some(error)),
    };

    // Different Gmail label rows may refer to the same server message. Send its newest
    // change once and retire all older revisions of that target only on success.
    let mut targets = HashMap::new();
    for change in changes {
        if let Some(target) = RemoteMessageRef::from_id(&change.message_id) {
            let (read, sequences) = targets.entry(target).or_insert_with(|| (false, Vec::new()));
            *read = change.is_read;
            sequences.push(change.sequence);
        }
    }
    let provider = HttpMailProvider::for_server(server);
    let http = match (provider, &credentials) {
        (Some(provider), AccountCredentials::OAuth2 { access_token, .. })
            if provider.has_read_write_scope(server) =>
        {
            Some(HttpMailClient::new(provider, access_token.as_str()))
        }
        _ => None,
    };
    let mut imap = None;
    let mut confirmed = Vec::with_capacity(changes.len());
    let mut first_error = None;
    for (target, (read, sequences)) in targets {
        let result = match target {
            RemoteMessageRef::Imap { account: owner, mailbox, uid_validity, uid } => {
                if owner != account.id.as_str() {
                    Err("邮件标识与账号不匹配".to_owned())
                } else if !super::imap_available(server, false) {
                    Err("此邮件来自 IMAP；请使用 IMAP 权限重新授权同一账号后刷新".to_owned())
                } else {
                    if imap.is_none() {
                        imap = Some(with_deadline(ImapTlsClient::connect(
                            &server.imap, &server.username, &credentials,
                        )).await);
                    }
                    match imap.as_mut().expect("initialized IMAP connection") {
                        Ok(client) => match tokio::time::timeout(DEADLINE, client.set_read(mailbox, uid_validity, uid, read)).await {
                            Ok(result) => result.map_err(|error| error.to_string()),
                            Err(_) => {
                                imap = Some(Err(TIMEOUT.to_owned()));
                                Err(TIMEOUT.to_owned())
                            }
                        },
                        Err(error) => Err(error.clone()),
                    }
                }
            }
            RemoteMessageRef::Gmail(id) | RemoteMessageRef::Graph(id) => {
                let expected = match target {
                    RemoteMessageRef::Gmail(_) => HttpMailProvider::Gmail,
                    _ => HttpMailProvider::MicrosoftGraph,
                };
                match &http {
                    Some(client) if provider == Some(expected) => with_deadline(client.set_read(id, read)).await,
                    _ => Err(format!("{} 需要邮件读写权限，请重新授权同一账号后刷新", expected.label())),
                }
            }
        };
        match result {
            Ok(()) => confirmed.extend(sequences.into_iter().map(|sequence| (sequence, read))),
            Err(error) if first_error.is_none() => first_error = Some(error),
            Err(_) => {}
        }
    }
    (confirmed, first_error)
}

async fn with_deadline<T, E: Display>(future: impl Future<Output = Result<T, E>>) -> Result<T, String> {
    tokio::time::timeout(DEADLINE, future).await
        .map_err(|_| TIMEOUT.to_owned())?
        .map_err(|error| error.to_string())
}
