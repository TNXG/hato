//! Gmail API and Microsoft Graph HTTP mail transport.
//!
//! OAuth accounts can sync and send through provider HTTP APIs as an
//! alternative to IMAP/SMTP. Listing fetches the newest messages and raw MIME
//! bodies, then uses the same RFC 5322 parser as IMAP so local messages keep
//! identical rendering, filtering, and storage semantics.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hato_domain::{
    AccountId, AccountServerConfig, AuthMethod, Draft, EmailAddress, FolderId, FolderKind, MessageDetail,
    MessageId, ThreadId,
};
use crate::backend::SyncCursor;
use serde_json::{Value, json};
use url::Url;

use crate::backend::{DeltaBatch, ProtoError};
use crate::http_client::{HttpRequest, HttpResponse};
use crate::imap_message::detail_from_bytes;

/// Provider implementations available over OAuth HTTP APIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMailProvider {
    Gmail,
    MicrosoftGraph,
}

impl HttpMailProvider {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gmail => "gmail",
            Self::MicrosoftGraph => "graph",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Gmail => "Gmail API",
            Self::MicrosoftGraph => "Microsoft Graph",
        }
    }

    fn default_base_url(self) -> &'static str {
        match self {
            Self::Gmail => "https://gmail.googleapis.com/gmail/v1",
            Self::MicrosoftGraph => "https://graph.microsoft.com/v1.0",
        }
    }

    /// Detect the HTTP-capable provider for an OAuth account.
    pub fn for_server(server: &AccountServerConfig) -> Option<Self> {
        let AuthMethod::OAuth2(cfg) = &server.auth else {
            return None;
        };
        if cfg.provider_id.eq_ignore_ascii_case("gmail")
            || cfg.auth_url.contains("accounts.google.com")
            || server.imap.host.to_ascii_lowercase().contains("gmail.com")
        {
            Some(Self::Gmail)
        } else if cfg.provider_id.eq_ignore_ascii_case("outlook")
            || cfg.auth_url.contains("login.microsoftonline.com")
            || server.imap.host.to_ascii_lowercase().contains("office365.com")
        {
            Some(Self::MicrosoftGraph)
        } else {
            None
        }
    }

    /// Whether the account's granted OAuth scopes allow reading mail over HTTP.
    pub fn has_sync_scope(self, server: &AccountServerConfig) -> bool {
        let AuthMethod::OAuth2(cfg) = &server.auth else {
            return false;
        };
        cfg.scopes.iter().any(|scope| match self {
            Self::Gmail => matches!(
                scope.as_str(),
                "https://mail.google.com/"
                    | "https://www.googleapis.com/auth/gmail.readonly"
                    | "https://www.googleapis.com/auth/gmail.modify"
            ),
            Self::MicrosoftGraph => matches!(
                scope.as_str(),
                "https://graph.microsoft.com/Mail.Read"
                    | "https://graph.microsoft.com/Mail.ReadWrite"
                    | "Mail.Read"
                    | "Mail.ReadWrite"
            ),
        })
    }

    /// Whether the account's granted OAuth scopes allow changing mail read state.
    pub fn has_read_write_scope(self, server: &AccountServerConfig) -> bool {
        let AuthMethod::OAuth2(cfg) = &server.auth else {
            return false;
        };
        cfg.scopes.iter().any(|scope| match self {
            Self::Gmail => matches!(
                scope.as_str(),
                "https://mail.google.com/" | "https://www.googleapis.com/auth/gmail.modify"
            ),
            Self::MicrosoftGraph => matches!(
                scope.as_str(),
                "https://graph.microsoft.com/Mail.ReadWrite" | "Mail.ReadWrite"
            ),
        })
    }

    /// Whether the account's granted OAuth scopes allow sending mail over HTTP.
    pub fn has_send_scope(self, server: &AccountServerConfig) -> bool {
        let AuthMethod::OAuth2(cfg) = &server.auth else {
            return false;
        };
        cfg.scopes.iter().any(|scope| match self {
            Self::Gmail => matches!(
                scope.as_str(),
                "https://mail.google.com/"
                    | "https://www.googleapis.com/auth/gmail.send"
                    | "https://www.googleapis.com/auth/gmail.compose"
                    | "https://www.googleapis.com/auth/gmail.modify"
            ),
            Self::MicrosoftGraph => matches!(
                scope.as_str(),
                "https://graph.microsoft.com/Mail.Send"
                    | "https://graph.microsoft.com/Mail.ReadWrite"
                    | "Mail.Send"
                    | "Mail.ReadWrite"
            ),
        })
    }
}

/// Stateless HTTP mail client bound to an OAuth access token.
pub struct HttpMailClient {
    provider: HttpMailProvider,
    base_url: String,
    access_token: String,
}

impl HttpMailClient {
    /// Build a client against the provider's production API endpoint.
    pub fn new(provider: HttpMailProvider, access_token: impl Into<String>) -> Self {
        Self::with_base_url(provider, provider.default_base_url(), access_token)
    }

    /// Build a client against an explicit API base URL (useful for proxies and tests).
    pub fn with_base_url(
        provider: HttpMailProvider,
        base_url: impl Into<String>,
        access_token: impl Into<String>,
    ) -> Self {
        Self {
            provider,
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            access_token: access_token.into(),
        }
    }

    /// Fetch the newest messages from a provider's built-in folder.
    pub async fn sync_folder(
        &self,
        account_id: &AccountId,
        folder_id: &FolderId,
        kind: FolderKind,
        max_messages: usize,
    ) -> Result<DeltaBatch, ProtoError> {
        let limit = max_messages.clamp(1, 100);
        let added = match self.provider {
            HttpMailProvider::Gmail => self.sync_gmail(account_id, folder_id, kind, limit).await?,
            HttpMailProvider::MicrosoftGraph => {
                let mailbox = match kind {
                    FolderKind::Inbox => "inbox",
                    FolderKind::Sent => "sentitems",
                    FolderKind::Drafts => "drafts",
                    FolderKind::Trash => "deleteditems",
                    FolderKind::Junk => "junkemail",
                    FolderKind::Archive => "archive",
                    _ => return Err(unsupported_folder(kind)),
                };
                self.sync_graph(account_id, folder_id, mailbox, limit).await?
            }
        };
        Ok(DeltaBatch::new(added, Vec::new(), SyncCursor::new(1, 0, 0)))
    }

    /// Send a draft through the provider HTTP API and return its message id.
    pub async fn send_message(
        &self,
        draft: &Draft,
        raw_rfc5322: &str,
    ) -> Result<String, ProtoError> {
        match self.provider {
            HttpMailProvider::Gmail => self.send_gmail(raw_rfc5322).await,
            HttpMailProvider::MicrosoftGraph => self.send_graph(draft).await,
        }
    }

    /// Set a provider message's read state without changing its other labels or fields.
    pub async fn set_read(&self, remote_id: &str, is_read: bool) -> Result<(), ProtoError> {
        let (method, path, payload) = match self.provider {
            HttpMailProvider::Gmail => (
                "POST",
                "users/me/messages",
                if is_read {
                    json!({"removeLabelIds": ["UNREAD"]})
                } else {
                    json!({"addLabelIds": ["UNREAD"]})
                },
            ),
            HttpMailProvider::MicrosoftGraph => (
                "PATCH",
                "me/messages",
                json!({"isRead": is_read}),
            ),
        };
        let mut url = Url::parse(&format!("{}/{path}", self.base_url))
            .map_err(|err| api_error(err.to_string()))?;
        {
            let mut segments = url.path_segments_mut()
                .map_err(|_| api_error("invalid HTTP mail API base URL".to_owned()))?;
            segments.push(remote_id);
            if self.provider == HttpMailProvider::Gmail {
                segments.push("modify");
            }
        }
        let response = self.request(method, url.as_str())
            .body("application/json", payload.to_string().into_bytes())
            .send()
            .await?;
        if !response.is_success() {
            return Err(http_error(self.provider.label(), &response));
        }
        Ok(())
    }

    fn request(&self, method: &'static str, url: &str) -> HttpRequest {
        HttpRequest::new(method, url)
            .header("Authorization", format!("Bearer {}", self.access_token))
    }

    async fn get_json(&self, url: &str) -> Result<Value, ProtoError> {
        let response = self.request("GET", url).send().await?;
        decode_json(&response, self.provider.label())
    }

    async fn sync_gmail(
        &self,
        account_id: &AccountId,
        folder_id: &FolderId,
        kind: FolderKind,
        limit: usize,
    ) -> Result<Vec<MessageDetail>, ProtoError> {
        let label = match kind {
            FolderKind::Inbox => Some("INBOX"),
            FolderKind::Sent => Some("SENT"),
            FolderKind::Drafts => Some("DRAFT"),
            FolderKind::Trash => Some("TRASH"),
            FolderKind::Junk => Some("SPAM"),
            FolderKind::Archive => None,
            _ => return Err(unsupported_folder(kind)),
        };
        let mut list_url = Url::parse(&format!("{}/users/me/messages", self.base_url))
            .map_err(|err| api_error(err.to_string()))?;
        {
            let mut query = list_url.query_pairs_mut();
            if let Some(label) = label {
                query.append_pair("labelIds", label);
            } else {
                // Gmail has no Archive label.
                query.append_pair("q", "-in:inbox -in:sent -in:drafts");
            }
            query.append_pair("maxResults", &limit.to_string());
            if matches!(kind, FolderKind::Junk | FolderKind::Trash) {
                query.append_pair("includeSpamTrash", "true");
            }
        }
        let list = self.get_json(list_url.as_str()).await?;
        let items = list.get("messages").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let mut messages = Vec::with_capacity(items.len().min(limit));
        for id in items.iter().take(limit).filter_map(|item| item.get("id").and_then(Value::as_str)) {
            // Retain existing inbox ids. Other labels need their own local row because a
            // Gmail message can be in more than one label and the store has one folder per row.
            let local_id = if kind == FolderKind::Inbox {
                MessageId::new(format!("gmail:{id}"))
            } else {
                MessageId::new(format!("gmail-folder:{}:{folder_id}:{id}", folder_id.as_str().len()))
            };
            messages.push(self.fetch_gmail_message(account_id, folder_id, id, local_id).await?);
        }
        Ok(messages)
    }

    async fn fetch_gmail_message(
        &self,
        account_id: &AccountId,
        folder_id: &FolderId,
        id: &str,
        local_id: MessageId,
    ) -> Result<MessageDetail, ProtoError> {
        let mut url = Url::parse(&format!("{}/users/me/messages", self.base_url))
            .map_err(|err| api_error(err.to_string()))?;
        url.path_segments_mut()
            .map_err(|_| api_error("invalid Gmail API base URL".to_owned()))?
            .push(id);
        url.query_pairs_mut().append_pair("format", "raw");
        let item = self.get_json(url.as_str()).await?;
        let raw = item
            .get("raw")
            .and_then(Value::as_str)
            .ok_or_else(|| api_error("Gmail message response missing raw MIME".to_owned()))?;
        let bytes = URL_SAFE_NO_PAD
            .decode(raw.trim_end_matches('='))
            .map_err(|err| api_error(format!("invalid Gmail raw message encoding: {err}")))?;
        let labels: Vec<&str> = item
            .get("labelIds")
            .and_then(Value::as_array)
            .map(|labels| labels.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut flags = Vec::new();
        if !labels.contains(&"UNREAD") {
            flags.push("\\Seen".to_owned());
        }
        if labels.contains(&"STARRED") {
            flags.push("\\Flagged".to_owned());
        }
        let mut detail = detail_from_bytes(
            local_id,
            account_id.clone(),
            folder_id.clone(),
            &bytes,
            &flags,
        )?;
        if let Some(thread_id) = item.get("threadId").and_then(Value::as_str) {
            detail.summary.thread_id = ThreadId::new(format!("gmail:{thread_id}"));
        }
        Ok(detail)
    }

    async fn sync_graph(
        &self,
        account_id: &AccountId,
        folder_id: &FolderId,
        mailbox: &str,
        limit: usize,
    ) -> Result<Vec<MessageDetail>, ProtoError> {
        let mut list_url = Url::parse(&format!("{}/me/mailFolders/{mailbox}/messages", self.base_url))
            .map_err(|err| api_error(err.to_string()))?;
        list_url
            .query_pairs_mut()
            .append_pair("$top", &limit.to_string())
            .append_pair("$orderby", "receivedDateTime desc")
            .append_pair("$select", "id,conversationId,isRead,flag,receivedDateTime");
        let list = self.get_json(list_url.as_str()).await?;
        let items = list
            .get("value")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut messages = Vec::with_capacity(items.len().min(limit));
        for item in items.iter().take(limit) {
            let Some(id) = item.get("id").and_then(Value::as_str) else {
                continue;
            };
            messages.push(
                self.fetch_graph_message(account_id, folder_id, id, item)
                    .await?,
            );
        }
        Ok(messages)
    }

    async fn fetch_graph_message(
        &self,
        account_id: &AccountId,
        folder_id: &FolderId,
        id: &str,
        item: &Value,
    ) -> Result<MessageDetail, ProtoError> {
        let mut url = Url::parse(&format!("{}/me/messages", self.base_url))
            .map_err(|err| api_error(err.to_string()))?;
        url.path_segments_mut()
            .map_err(|_| api_error("invalid Graph API base URL".to_owned()))?
            .push(id)
            .push("$value");
        let response = self.request("GET", url.as_str()).send().await?;
        if !response.is_success() {
            return Err(http_error("Microsoft Graph", &response));
        }
        let mut flags = Vec::new();
        if item.get("isRead").and_then(Value::as_bool) == Some(true) {
            flags.push("\\Seen".to_owned());
        }
        if item
            .pointer("/flag/flagStatus")
            .and_then(Value::as_str)
            == Some("flagged")
        {
            flags.push("\\Flagged".to_owned());
        }
        let message_id = MessageId::new(format!("graph:{id}"));
        let mut detail = detail_from_bytes(
            message_id,
            account_id.clone(),
            folder_id.clone(),
            &response.body,
            &flags,
        )?;
        if let Some(conversation_id) = item.get("conversationId").and_then(Value::as_str) {
            detail.summary.thread_id = ThreadId::new(format!("graph:{conversation_id}"));
        }
        Ok(detail)
    }

    async fn send_gmail(&self, raw_rfc5322: &str) -> Result<String, ProtoError> {
        let body = json!({ "raw": URL_SAFE_NO_PAD.encode(raw_rfc5322.as_bytes()) }).to_string();
        let url = format!("{}/users/me/messages/send", self.base_url);
        let response = self
            .request("POST", &url)
            .body("application/json", body.into_bytes())
            .send()
            .await?;
        let json = decode_json(&response, "Gmail API")?;
        json.get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| api_error("Gmail send response missing message id".to_owned()))
    }

    async fn send_graph(&self, draft: &Draft) -> Result<String, ProtoError> {
        let payload = json!({
            "saveToSentItems": true,
            "message": {
                "subject": draft.subject,
                "body": {"contentType": "Text", "content": draft.body_markdown},
                "toRecipients": recipients(&draft.to),
                "ccRecipients": recipients(&draft.cc),
                "bccRecipients": recipients(&draft.bcc),
            }
        });
        let url = format!("{}/me/sendMail", self.base_url);
        let response = self
            .request("POST", &url)
            .body("application/json", payload.to_string().into_bytes())
            .send()
            .await?;
        if !response.is_success() {
            return Err(http_error("Microsoft Graph", &response));
        }
        Ok("graph:sent".to_owned())
    }
}

fn unsupported_folder(kind: FolderKind) -> ProtoError {
    ProtoError::InvalidInput(format!("HTTP 邮件接口不支持该文件夹：{kind}"))
}

fn recipients(addresses: &[EmailAddress]) -> Value {
    Value::Array(
        addresses
            .iter()
            .map(|address| json!({"emailAddress": {"address": address.address}}))
            .collect(),
    )
}

fn decode_json(response: &HttpResponse, context: &str) -> Result<Value, ProtoError> {
    if !response.is_success() {
        return Err(http_error(context, response));
    }
    serde_json::from_str(&response.text()).map_err(|err| {
        ProtoError::InvalidResponse(format!(
            "{context} returned invalid JSON (HTTP {}): {err}",
            response.status
        ))
    })
}

fn http_error(context: &str, response: &HttpResponse) -> ProtoError {
    let snippet: String = response.text().chars().take(300).collect();
    ProtoError::InvalidResponse(format!(
        "{context} HTTP {}: {snippet}",
        response.status
    ))
}

fn api_error(message: String) -> ProtoError {
    ProtoError::InvalidResponse(message)
}
