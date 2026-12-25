//! Pure IMAP and SMTP wire framing: command builders and response parsers.
//!
//! Every function here is deterministic and transport-free so protocol
//! behavior can be tested without connecting to a live mail server.

mod imap;
mod smtp;

pub use imap::{
    ImapFetchItem, ImapMailboxStatus, ImapResponse, ImapStatus, ImapVanished, QResyncParams,
    format_uid_set, imap_done, imap_idle, imap_login, imap_logout, imap_quote, imap_select,
    imap_select_qresync, imap_tag, imap_uid_fetch, imap_uid_fetch_changed_since,
    parse_fetch_line, parse_imap_response_line, parse_select_response, parse_uid_set,
    parse_vanished_line,
};
pub use smtp::{
    SmtpReply, dot_stuff, normalize_crlf, parse_smtp_line, parse_smtp_reply,
    parse_smtp_response, smtp_data, smtp_data_payload, smtp_ehlo, smtp_mail_from, smtp_quit,
    smtp_rcpt_to, smtp_rset,
};
