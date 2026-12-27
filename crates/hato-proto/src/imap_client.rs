//! Generic async IMAP client over any `AsyncRead + AsyncWrite + Unpin` stream.

use hato_domain::{AccountId, FolderId};
use hato_secret::AccountCredentials;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::backend::{DeltaBatch, ProtoError, SyncCursor};
use crate::framing::{
    ImapResponse, ImapStatus, format_uid_set, imap_login, imap_logout, imap_quote, imap_tag,
    parse_imap_response_line,
};
use crate::imap_io::{ImapWire, first_line};
use crate::imap_message::detail_from_bytes;
use crate::imap_parse::{
    parse_fetch_frame, parse_list_frames, parse_search_frames, parse_select_frames,
};
use crate::xoauth2::encode_xoauth2;

/// Exact wire mailbox name and LIST attributes, including RFC 6154 special-use flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImapMailbox {
    pub name: String,
    pub flags: Vec<String>,
}

impl ImapMailbox {
    pub fn has_flag(&self, flag: &str) -> bool {
        self.flags.iter().any(|value| value.eq_ignore_ascii_case(flag))
    }

    pub fn is_selectable(&self) -> bool {
        !self.has_flag("\\Noselect") && !self.has_flag("\\NonExistent")
    }
}

/// Async IMAP client that owns a wire stream and a monotonic command tag.
pub struct ImapClient<S> {
    wire: ImapWire<S>,
    next_tag: u32,
}

impl<S: AsyncRead + AsyncWrite + Unpin> ImapClient<S> {
    fn new(stream: S) -> Self {
        Self {
            wire: ImapWire::new(stream),
            next_tag: 1,
        }
    }

    /// Read the greeting and authenticate on an already-connected stream.
    pub async fn connect_stream(
        stream: S,
        username: &str,
        creds: &AccountCredentials,
    ) -> Result<Self, ProtoError> {
        let mut client = Self::new(stream);
        client.init(username, creds).await?;
        Ok(client)
    }

    /// Authenticate after STARTTLS, when the server greeting has already been read.
    pub(crate) async fn connect_after_starttls(
        stream: S,
        username: &str,
        creds: &AccountCredentials,
    ) -> Result<Self, ProtoError> {
        let mut client = Self::new(stream);
        client.authenticate(username, creds).await?;
        Ok(client)
    }

    /// Authenticate with LOGIN or SASL XOAUTH2 on an established stream.
    pub async fn authenticate(
        &mut self,
        username: &str,
        creds: &AccountCredentials,
    ) -> Result<(), ProtoError> {
        match creds {
            AccountCredentials::Password(password) => {
                let tag = self.take_tag();
                let command = imap_login(&tag, username, password);
                self.wire.write_line(command.as_bytes()).await?;
                self.await_auth_result(&tag, "LOGIN").await
            }
            AccountCredentials::OAuth2 { access_token, .. } => {
                let tag = self.take_tag();
                let command = format!("{tag} AUTHENTICATE XOAUTH2\r\n");
                self.wire.write_line(command.as_bytes()).await?;
                let payload = encode_xoauth2(username, access_token);
                let mut sent = false;
                loop {
                    let frame = self.wire.read_frame().await?;
                    let line = first_line(&frame);
                    match parse_imap_response_line(&line)? {
                        ImapResponse::Continuation(_) => {
                            if sent {
                                self.wire.write_line(b"\r\n").await?;
                            } else {
                                let line = format!("{payload}\r\n");
                                self.wire.write_line(line.as_bytes()).await?;
                                sent = true;
                            }
                        }
                        ImapResponse::Tagged { tag: got, status, text } if got == tag => {
                            if status == ImapStatus::Ok {
                                return Ok(());
                            }
                            return Err(ProtoError::Auth(format!("IMAP XOAUTH2 failed: {text}")));
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    async fn init(&mut self, username: &str, creds: &AccountCredentials) -> Result<(), ProtoError> {
        let greeting = self.wire.read_frame().await?;
        let first = first_line(&greeting);
        match parse_imap_response_line(&first)? {
            ImapResponse::Untagged(text) => {
                let upper = text.trim_start().to_ascii_uppercase();
                if upper.starts_with("PREAUTH") {
                    return Ok(());
                }
                if !upper.starts_with("OK") {
                    return Err(ProtoError::InvalidResponse(format!(
                        "unexpected IMAP greeting: {first}"
                    )));
                }
            }
            ImapResponse::Tagged { status: ImapStatus::PreAuth, .. } => return Ok(()),
            ImapResponse::Tagged { status: ImapStatus::Ok, .. } => {}
            _ => {
                return Err(ProtoError::InvalidResponse(format!(
                    "unexpected IMAP greeting: {first}"
                )));
            }
        }
        self.authenticate(username, creds).await
    }

    fn take_tag(&mut self) -> String {
        let tag = imap_tag(self.next_tag);
        self.next_tag = self.next_tag.saturating_add(1);
        tag
    }

    async fn await_auth_result(&mut self, tag: &str, mechanism: &str) -> Result<(), ProtoError> {
        loop {
            let frame = self.wire.read_frame().await?;
            let line = first_line(&frame);
            match parse_imap_response_line(&line)? {
                ImapResponse::Tagged { tag: got, status, text } if got == tag => {
                    if status == ImapStatus::Ok {
                        return Ok(());
                    }
                    return Err(ProtoError::Auth(format!("IMAP {mechanism} failed: {text}")));
                }
                ImapResponse::Continuation(_) => {
                    return Err(ProtoError::Auth(format!(
                        "unexpected IMAP continuation during {mechanism}"
                    )));
                }
                _ => {}
            }
        }
    }

    async fn execute(&mut self, command: &str) -> Result<Vec<Vec<u8>>, ProtoError> {
        let tag = self.take_tag();
        let line = format!("{tag} {command}\r\n");
        self.wire.write_line(line.as_bytes()).await?;
        let mut frames = Vec::new();
        loop {
            let frame = self.wire.read_frame().await?;
            let first = first_line(&frame);
            match parse_imap_response_line(&first)? {
                ImapResponse::Tagged { tag: got, status, text } if got == tag => {
                    if status == ImapStatus::Ok {
                        frames.push(frame);
                        return Ok(frames);
                    }
                    return Err(ProtoError::InvalidResponse(format!(
                        "IMAP command failed: {text}"
                    )));
                }
                ImapResponse::Continuation(_) => {
                    return Err(ProtoError::InvalidResponse(
                        "unexpected IMAP continuation".to_owned(),
                    ));
                }
                _ => frames.push(frame),
            }
        }
    }

    /// Return all mailbox names reported by `LIST "" "*"`.
    pub async fn list_mailboxes(&mut self) -> Result<Vec<String>, ProtoError> {
        Ok(self.list_mailbox_info().await?.into_iter().map(|mailbox| mailbox.name).collect())
    }

    /// List exact mailbox names together with special-use and selectability flags.
    pub async fn list_mailbox_info(&mut self) -> Result<Vec<ImapMailbox>, ProtoError> {
        let frames = self.execute("LIST \"\" \"*\"").await?;
        parse_list_frames(&frames)
    }

    /// Select `mailbox`, search for new UIDs, fetch bodies, and build a delta.
    pub async fn sync_mailbox(
        &mut self,
        mailbox: &str,
        account_id: &AccountId,
        folder_id: &FolderId,
        cursor: &SyncCursor,
        max_messages: usize,
    ) -> Result<DeltaBatch, ProtoError> {
        let select = format!("SELECT {}", imap_quote(mailbox));
        let select_frames = self.execute(&select).await?;
        let status = parse_select_frames(&select_frames)?;
        let uid_validity = status.uid_validity.unwrap_or(cursor.uid_validity);
        let full_sync = cursor.uid_validity != uid_validity || cursor.last_uid == 0;
        let search = if full_sync {
            "UID SEARCH ALL".to_owned()
        } else {
            format!("UID SEARCH UID {}:*", cursor.last_uid.saturating_add(1))
        };
        let search_frames = self.execute(&search).await?;
        let uids = parse_search_frames(&search_frames)?;
        // SEARCH n:* may also return the last UID when n exceeds UIDNEXT.
        let selected: Vec<u64> = uids.into_iter()
            .filter(|uid| full_sync || *uid > cursor.last_uid)
            .take(max_messages).collect();
        let mut added = Vec::new();
        let mut highest = if full_sync { 0 } else { cursor.last_uid };
        if !selected.is_empty() {
            let set = format_uid_set(&selected);
            let fetch = format!("UID FETCH {set} (UID BODY.PEEK[] FLAGS)");
            let fetch_frames = self.execute(&fetch).await?;
            for frame in &fetch_frames {
                let Some((uid, flags, body)) = parse_fetch_frame(frame)? else {
                    continue;
                };
                if !selected.contains(&uid) {
                    continue;
                }
                // UID is scoped to an account, an exact mailbox, and UIDVALIDITY.
                // Length prefixes avoid collisions in names containing separators.
                let id = hato_domain::MessageId::new(format!(
                    "imap:{}:{}:{}:{}:{}:{}",
                    account_id.as_str().len(), account_id.as_str(),
                    mailbox.len(), mailbox, uid_validity, uid
                ));
                let detail =
                    detail_from_bytes(id, account_id.clone(), folder_id.clone(), &body, &flags)?;
                added.push(detail);
                highest = highest.max(uid);
            }
        }
        let modseq = if full_sync { 0 } else { cursor.highest_modseq };
        let next_cursor = SyncCursor::new(uid_validity, highest, modseq);
        Ok(DeltaBatch::new(added, Vec::new(), next_cursor))
    }

    /// Set read state only while the mailbox still has the expected UID generation.
    pub async fn set_read(
        &mut self,
        mailbox: &str,
        uid_validity: u64,
        uid: u64,
        is_read: bool,
    ) -> Result<(), ProtoError> {
        let select = format!("SELECT {}", imap_quote(mailbox));
        let frames = self.execute(&select).await?;
        let status = parse_select_frames(&frames)?;
        if status.uid_validity != Some(uid_validity) {
            return Err(ProtoError::InvalidResponse(format!(
                "IMAP UIDVALIDITY changed or missing: expected {uid_validity}, got {:?}",
                status.uid_validity
            )));
        }
        self.store_selected_flags(uid, is_read, &["\\Seen"]).await
    }

    /// Add or remove flags on a single message UID.
    pub async fn store_flags(
        &mut self,
        mailbox: &str,
        uid: u64,
        add: bool,
        flags: &[&str],
    ) -> Result<(), ProtoError> {
        let select = format!("SELECT {}", imap_quote(mailbox));
        self.execute(&select).await?;
        self.store_selected_flags(uid, add, flags).await
    }

    async fn store_selected_flags(
        &mut self,
        uid: u64,
        add: bool,
        flags: &[&str],
    ) -> Result<(), ProtoError> {
        let operation = if add { "+FLAGS.SILENT" } else { "-FLAGS.SILENT" };
        let store = format!("UID STORE {uid} {operation} ({})", flags.join(" "));
        self.execute(&store).await?;
        Ok(())
    }

    /// Send `LOGOUT` and close the session.
    pub async fn logout(mut self) -> Result<(), ProtoError> {
        let tag = self.take_tag();
        self.wire.write_line(imap_logout(&tag).as_bytes()).await?;
        loop {
            match self.wire.read_frame().await {
                Ok(frame) => {
                    let first = first_line(&frame);
                    if let Ok(ImapResponse::Tagged { tag: got, status, text }) =
                        parse_imap_response_line(&first)
                        && got == tag
                    {
                        if matches!(status, ImapStatus::Ok | ImapStatus::Bye) {
                            return Ok(());
                        }
                        return Err(ProtoError::InvalidResponse(format!(
                            "IMAP LOGOUT failed: {text}"
                        )));
                    }
                }
                Err(ProtoError::Io(_)) => return Ok(()),
                Err(err) => return Err(err),
            }
        }
    }
}
