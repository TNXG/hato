//! Real async IMAP over implicit TLS or STARTTLS.

use std::io;

use hato_domain::{AccountId, FolderId, ImapConfig, TlsMode};
use hato_secret::AccountCredentials;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::backend::{DeltaBatch, ProtoError, SyncCursor};
use crate::framing::{ImapResponse, ImapStatus, parse_imap_response_line};
use crate::imap_client::{ImapClient, ImapMailbox};
use crate::tcp::connect_tcp;
use crate::tls::{TlsStream, connect_implicit_tls, upgrade_starttls};

/// IMAP client bound to a pure-Rust TLS stream.
pub struct ImapTlsClient {
    inner: ImapClient<TlsStream>,
}

impl ImapTlsClient {
    /// Connect over implicit TLS (993) or STARTTLS (143), then authenticate.
    pub async fn connect(
        cfg: &ImapConfig,
        username: &str,
        creds: &AccountCredentials,
    ) -> Result<Self, ProtoError> {
        cfg.validate()
            .map_err(|err| ProtoError::InvalidInput(err.to_string()))?;
        let inner = match cfg.tls {
            TlsMode::ImplicitTls => {
                let stream = connect_implicit_tls(&cfg.host, cfg.port, "imaps").await?;
                ImapClient::connect_stream(stream, username, creds).await?
            }
            TlsMode::StartTls => {
                let stream = starttls_stream(&cfg.host, cfg.port).await?;
                ImapClient::connect_after_starttls(stream, username, creds).await?
            }
        };
        Ok(Self { inner })
    }

    /// Connect, list mailboxes, and log out to verify credentials.
    pub async fn test_connection(
        cfg: &ImapConfig,
        username: &str,
        creds: &AccountCredentials,
    ) -> Result<(), ProtoError> {
        let mut client = Self::connect(cfg, username, creds).await?;
        client.list_mailboxes().await?;
        client.logout().await
    }

    /// List mailboxes with `LIST "" "*"`.
    pub async fn list_mailboxes(&mut self) -> Result<Vec<String>, ProtoError> {
        self.inner.list_mailboxes().await
    }

    /// List exact mailbox names and special-use attributes.
    pub async fn list_mailbox_info(&mut self) -> Result<Vec<ImapMailbox>, ProtoError> {
        self.inner.list_mailbox_info().await
    }

    /// Synchronize a mailbox into a delta batch.
    pub async fn sync_mailbox(
        &mut self,
        mailbox: &str,
        account_id: &AccountId,
        folder_id: &FolderId,
        cursor: &SyncCursor,
        max_messages: usize,
    ) -> Result<DeltaBatch, ProtoError> {
        self.inner
            .sync_mailbox(mailbox, account_id, folder_id, cursor, max_messages)
            .await
    }

    /// Set read state only if the mailbox's UIDVALIDITY still matches the message.
    pub async fn set_read(
        &mut self,
        mailbox: &str,
        uid_validity: u64,
        uid: u64,
        is_read: bool,
    ) -> Result<(), ProtoError> {
        self.inner.set_read(mailbox, uid_validity, uid, is_read).await
    }

    /// Add or remove flags on a message UID.
    pub async fn store_flags(
        &mut self,
        mailbox: &str,
        uid: u64,
        add: bool,
        flags: &[&str],
    ) -> Result<(), ProtoError> {
        self.inner.store_flags(mailbox, uid, add, flags).await
    }

    /// Send `LOGOUT` and close the TLS session.
    pub async fn logout(self) -> Result<(), ProtoError> {
        self.inner.logout().await
    }
}

async fn starttls_stream(host: &str, port: u16) -> Result<TlsStream, ProtoError> {
    let mut tcp = connect_tcp(host, port, "imap").await?;
    let greeting = read_line_slow(&mut tcp).await?;
    match parse_imap_response_line(&greeting)? {
        ImapResponse::Untagged(text) if text.trim_start().to_ascii_uppercase().starts_with("OK") => {}
        _ => {
            return Err(ProtoError::InvalidResponse(format!(
                "unexpected IMAP greeting: {greeting}"
            )));
        }
    }
    tcp.write_all(b"A0000 STARTTLS\r\n").await?;
    tcp.flush().await?;
    loop {
        let line = read_line_slow(&mut tcp).await?;
        if let ImapResponse::Tagged { tag, status, text } = parse_imap_response_line(&line)?
            && tag == "A0000"
        {
            if status != ImapStatus::Ok {
                return Err(ProtoError::InvalidResponse(format!(
                    "STARTTLS rejected: {text}"
                )));
            }
            break;
        }
    }
    upgrade_starttls(tcp, host, port).await
}

async fn read_line_slow(tcp: &mut TcpStream) -> Result<String, ProtoError> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let read = tcp.read(&mut byte).await?;
        if read == 0 {
            return Err(ProtoError::Io(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "connection closed before IMAP response",
            )));
        }
        line.push(byte[0]);
        if line.ends_with(b"\r\n") {
            break;
        }
        if line.len() > 16 * 1024 {
            return Err(ProtoError::InvalidResponse("IMAP line too long".to_owned()));
        }
    }
    Ok(String::from_utf8_lossy(&line)
        .trim_end_matches(['\r', '\n'])
        .to_owned())
}
