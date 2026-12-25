#![forbid(unsafe_code)]
//! Protocol layer for hato: mail backend contract, a real filesystem maildir
//! backend, pure RFC-compliant IMAP/SMTP framing helpers, and real async
//! IMAP/SMTP TLS + OAuth2 PKCE + SASL XOAUTH2 clients.

mod backend;
mod framing;
mod http_client;
mod http_mail;
mod imap_client;
mod imap_io;
mod imap_message;
mod imap_parse;
mod imap_tls;
mod maildir;
mod oauth2;
mod oauth_callback;
mod presets;
mod smtp_client;
mod smtp_tls;
mod tcp;
mod tls;
mod xoauth2;

pub use backend::{DeltaBatch, MailBackend, ProtoError, ProtoResult, SyncCursor};
pub use framing::{
    ImapFetchItem, ImapMailboxStatus, ImapResponse, ImapStatus, ImapVanished, QResyncParams,
    SmtpReply, dot_stuff, format_uid_set, imap_done, imap_idle, imap_login, imap_logout,
    imap_quote, imap_select, imap_select_qresync, imap_tag, imap_uid_fetch,
    imap_uid_fetch_changed_since, normalize_crlf, parse_fetch_line,
    parse_imap_response_line, parse_select_response, parse_smtp_line, parse_smtp_reply,
    parse_smtp_response, parse_uid_set, parse_vanished_line, smtp_data, smtp_data_payload,
    smtp_ehlo, smtp_mail_from, smtp_quit, smtp_rcpt_to, smtp_rset,
};
pub use http_mail::{HttpMailClient, HttpMailProvider};
pub use imap_client::{ImapClient, ImapMailbox};
pub use imap_tls::ImapTlsClient;
pub use maildir::LocalMaildirBackend;
pub use oauth2::{OAuth2Client, OAuth2Identity, OAuth2PendingFlow, OAuth2TokenResponse, PkcePair};
pub use presets::{OAuth2Endpoints, ProviderPreset};
pub use smtp_client::SmtpClient;
pub use smtp_tls::SmtpTlsClient;
pub use tls::{TlsStream, client_config_with_webpki};
pub use xoauth2::{encode_auth_plain, encode_xoauth2};
