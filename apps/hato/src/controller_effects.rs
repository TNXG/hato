#![forbid(unsafe_code)]
//! Account, sync, send, and background-event handling for [`HatoController`].

use std::time::{SystemTime, UNIX_EPOCH};

use hato_domain::{
    Account, AccountId, Draft, EmailAddress, Folder, FolderId, FolderKind, MessageDetail, MessageId,
    MessageSummary, PgpStatus, SyncState, ThreadId,
};
use hato_proto::{MailBackend, SyncCursor};
use hato_ui::{AppState, OnboardingForm, OnboardingStep, Route};

use crate::controller::{ControllerError, HatoController};
use crate::sync_worker::SyncEvent;

impl HatoController {
    pub(crate) fn send_draft(
        &mut self,
        state: &mut AppState,
        draft: &Draft,
    ) -> Result<(), ControllerError> {
        if let Err(err) = draft.validate_for_send() {
            state.status_notice = Some(err.to_string());
            return Ok(());
        }
        let account = state.accounts.iter().find(|a| a.id == draft.account_id).cloned();
        let from_email = account
            .as_ref()
            .map_or_else(|| "hato@localhost".to_owned(), |a| a.email.clone());
        let from_header = account
            .as_ref()
            .map_or_else(|| from_email.clone(), Account::formatted_address);
        let to: Vec<String> = draft.to.iter().map(|a| a.address.clone()).collect();
        let cc: Vec<String> = draft.cc.iter().map(|a| a.address.clone()).collect();
        let raw = hato_mime::build_rfc5322_message(
            &from_header,
            &to,
            &cc,
            &draft.subject,
            &draft.body_markdown,
            draft.in_reply_to.as_ref().map(MessageId::as_str),
        );
        let recipients: Vec<String> = draft
            .to
            .iter()
            .chain(&draft.cc)
            .chain(&draft.bcc)
            .map(|a| a.address.clone())
            .collect();
        if let Some(remote) = account.as_ref().filter(|a| a.server.is_some()) {
            state.status_notice = Some("正在发送…".to_owned());
            self.worker.send_smtp(
                remote.clone(),
                draft.clone(),
                from_email,
                recipients,
                raw,
                state.settings.oauth_sync_preference,
            );
            return Ok(());
        }
        let stem = match &self.backend {
            Some(backend) => match backend.send_raw_message(&from_email, &recipients, &raw) {
                Ok(stem) => Some(stem),
                Err(err) => {
                    state.status_notice = Some(err.to_string());
                    return Ok(());
                }
            },
            None => None,
        };
        let id = MessageId::new(stem.map_or_else(
            || format!("sent-{}", draft.id),
            |stem| format!("local:{stem}"),
        ));
        let folder = self.folder_id(FolderKind::Sent, "sent")?;
        let detail = build_sent_detail(draft, id, folder, account.as_ref(), raw.len());
        self.store.upsert_message(&detail)?;
        state.sync_state = SyncState::Idle;
        state.status_notice = Some("已发送".to_owned());
        Ok(())
    }

    pub(crate) fn refresh_inbox(&mut self, state: &mut AppState) -> Result<(), ControllerError> {
        self.read_push_requested = true;
        let inbox_view = state.selected_tag.is_none() && state.selected_folder.as_ref()
            .map_or(true, |id| state.folders.iter()
                .any(|folder| &folder.id == id && folder.kind == FolderKind::Inbox));
        if let Some(backend) = &self.backend
            && inbox_view
        {
            let batch = backend.sync_delta(&self.cursor)?;
            for message in &batch.added {
                self.store.upsert_message(message)?;
            }
            for id in &batch.removed {
                self.store.delete_message(id)?;
            }
            self.cursor = batch.next_cursor;
            let inbox = self.folder_id(FolderKind::Inbox, "inbox").ok();
            let report = hato_filter::run_rules_on_folder(&self.store, inbox.as_ref())?;
            if !batch.added.is_empty() || !batch.removed.is_empty() {
                state.status_notice = Some(format!(
                    "已同步 {} 封新邮件，命中 {} 条规则",
                    batch.added.len(),
                    report.rule_hits
                ));
            }
        }
        for (account, folder) in self.refresh_targets(state)? {
            self.spawn_folder_sync(state, account, folder)?;
        }
        Ok(())
    }

    /// Resolve refresh scope without substituting INBOX for local or virtual views.
    pub(crate) fn refresh_targets(
        &self,
        state: &AppState,
    ) -> Result<Vec<(Account, Folder)>, ControllerError> {
        if state.selected_tag.is_some() {
            return Ok(Vec::new());
        }
        let folders = self.store.list_folders()?;
        let accounts = self.store.list_accounts()?;
        let selected = match &state.selected_folder {
            Some(id) => match folders.iter().find(|folder| &folder.id == id) {
                Some(folder) => Some(folder),
                None => return Ok(Vec::new()),
            },
            None => None,
        };
        if let Some(folder) = selected.filter(|folder| folder.kind != FolderKind::Inbox) {
            if folder.kind == FolderKind::Starred {
                return Ok(Vec::new());
            }
            return Ok(accounts.into_iter()
                .find(|account| account.server.is_some()
                    && folder.account_id.as_ref() == Some(&account.id))
                .map(|account| vec![(account, folder.clone())])
                .unwrap_or_default());
        }
        accounts.into_iter().filter(|account| account.server.is_some())
            .map(|account| {
                let folder = self.account_inbox_folder(&account.id)?;
                Ok((account, folder))
            }).collect()
    }

    pub(crate) fn remove_account(
        &mut self,
        state: &mut AppState,
        id: &AccountId,
    ) -> Result<(), ControllerError> {
        self.worker.delete_credentials(id)?;
        self.store.delete_account(id)?;
        state.collapsed_accounts.retain(|account_id| account_id != id);
        self.refresh(state)?;
        if state.accounts.is_empty() {
            state.open_onboarding(false);
            state.onboarding = OnboardingForm::default();
            state.selected_folder = None;
            state.clear_selected_message();
        }
        Ok(())
    }

    pub(crate) fn sync_account_by_id(
        &mut self,
        state: &mut AppState,
        id: &AccountId,
    ) -> Result<(), ControllerError> {
        let account = self
            .store
            .list_accounts()?
            .into_iter()
            .find(|account| &account.id == id);
        match account {
            Some(account) => {
                self.read_push_requested = true;
                self.spawn_sync(state, account)
            }
            None => {
                state.status_notice = Some("未找到邮箱账号".to_owned());
                Ok(())
            }
        }
    }

    fn spawn_sync(&mut self, state: &mut AppState, account: Account) -> Result<(), ControllerError> {
        if account.server.is_none() {
            state.status_notice = Some("该账号未配置 IMAP/SMTP 服务器".to_owned());
            return Ok(());
        }
        let folder = self.account_inbox_folder(&account.id)?;
        self.spawn_folder_sync(state, account, folder)
    }

    fn spawn_folder_sync(
        &mut self, state: &mut AppState, account: Account, folder: Folder,
    ) -> Result<(), ControllerError> {
        let cursors = self.store.list_sync_cursors(&account.id)?.into_iter()
            .map(|(name, (validity, uid, modseq))| (name, SyncCursor::new(validity, uid, modseq)))
            .collect();
        let folders = self.store.list_folders()?;
        state.sync_state = SyncState::Syncing { detail: format!("正在同步 {}…", folder.name) };
        self.worker.sync_folder(
            account,
            folder,
            folders,
            cursors,
            state.settings.oauth_sync_preference,
        );
        Ok(())
    }

    fn account_inbox_folder(&self, account_id: &AccountId) -> Result<Folder, ControllerError> {
        let folders = self.store.list_folders()?;
        Ok(folders
            .into_iter()
            .find(|folder| {
                folder.kind == FolderKind::Inbox && folder.account_id.as_ref() == Some(account_id)
            })
            .unwrap_or_else(|| Folder {
                id: FolderId::new(format!("{}-inbox", account_id.as_str())),
                account_id: Some(account_id.clone()), name: "INBOX".to_owned(),
                kind: FolderKind::Inbox, unread_count: 0,
            }))
    }

    /// Apply worker events and flush queued reader actions whenever a read batch is idle.
    pub fn poll_background(&mut self, state: &mut AppState) -> Result<bool, ControllerError> {
        let events = self.worker.drain_events();
        let changed = !events.is_empty();
        for event in events {
            self.apply_sync_event(state, event)?;
        }
        if self.read_push_requested && self.read_pushes_in_flight == 0 {
            let pending = self.store.pending_read_changes()?;
            self.read_push_requested = false;
            let mut by_account = std::collections::HashMap::<_, Vec<_>>::new();
            for change in pending {
                by_account.entry(change.account_id.clone()).or_default().push(change);
            }
            for account in &state.accounts {
                if let Some(changes) = by_account.remove(&account.id) {
                    self.worker.push_read_changes(account.clone(), changes);
                    self.read_pushes_in_flight += 1;
                }
            }
        }
        Ok(changed)
    }

    /// Apply one background event to the store and UI state.
    pub fn apply_sync_event(
        &mut self,
        state: &mut AppState,
        event: SyncEvent,
    ) -> Result<(), ControllerError> {
        match event {
            SyncEvent::OAuthUrlReady(auth_url) => {
                state.sync_state = SyncState::WaitingOAuth { auth_url };
            }
            SyncEvent::LoginFailed(message) => {
                state.onboarding.use_oauth2 = false;
                state.sync_state = SyncState::Error(message.clone());
                state.status_notice = Some(message);
            }
            SyncEvent::LoginSucceeded { account } => {
                let from_connect = matches!(state.active_route, Route::Onboarding)
                    && state.onboarding.step == OnboardingStep::Connect;
                self.store.upsert_account(&account)?;
                self.store.ensure_default_folders(&account.id)?;
                self.refresh(state)?;
                self.select_default(state)?;
                if from_connect {
                    hato_ui::model::onboarding::set_edit_text(
                        &mut state.onboarding.email,
                        &account.email,
                    );
                    state.finish_onboarding_login();
                } else {
                    state.active_route = Route::Mail;
                    state.onboarding.can_cancel = false;
                    state.onboarding.connected = false;
                }
                self.read_push_requested = true;
                self.spawn_sync(state, account)?;
            }
            SyncEvent::ReadPushFinished { confirmed, error } => {
                self.read_pushes_in_flight -= 1;
                if self.store.confirm_read_changes(&confirmed)? {
                    self.refresh(state)?;
                }
                if error.is_some() || state.read_sync_error.is_some() {
                    if !self.store.has_pending_read_changes()? {
                        state.read_sync_error = None;
                    } else if let Some(error) = error {
                        state.read_sync_error = Some(error);
                    }
                }
            }
            SyncEvent::SyncCompleted { account_id, folder_name, folder_id, folders, batch } => {
                for folder in &folders {
                    self.store.upsert_folder(folder)?;
                }
                for message in &batch.added {
                    self.store.upsert_message(message)?;
                }
                for id in &batch.removed {
                    self.store.delete_message(id)?;
                }
                let cursor = batch.next_cursor;
                self.store.save_sync_cursor(
                    &account_id,
                    &folder_name,
                    cursor.uid_validity,
                    cursor.last_uid,
                    cursor.highest_modseq,
                )?;
                let report = hato_filter::run_rules_on_folder(&self.store, Some(&folder_id))?;
                state.sync_state = SyncState::Idle;
                self.refresh(state)?;
                state.status_notice = Some(format!(
                    "已同步 {} 封新邮件，命中 {} 条规则",
                    batch.added.len(),
                    report.rule_hits
                ));
            }
            SyncEvent::SyncFailed { account_id: _, message }
            | SyncEvent::SendFailed(message) => {
                state.sync_state = SyncState::Error(message.clone());
                state.status_notice = Some(message);
            }
            SyncEvent::SendSucceeded { draft, raw_len } => {
                let account = self
                    .store
                    .list_accounts()?
                    .into_iter()
                    .find(|account| account.id == draft.account_id);
                let folder = self.folder_id(FolderKind::Sent, "sent")?;
                let id = MessageId::new(format!("sent-{}", draft.id));
                let detail = build_sent_detail(&draft, id, folder, account.as_ref(), raw_len);
                self.store.upsert_message(&detail)?;
                state.sync_state = SyncState::Idle;
                state.status_notice = Some("已发送".to_owned());
                self.refresh(state)?;
            }
        }
        Ok(())
    }
}

pub(crate) fn build_sent_detail(
    draft: &Draft, id: MessageId, folder_id: FolderId,
    account: Option<&Account>, raw_len: usize,
) -> MessageDetail {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let from = match account {
        Some(a) => EmailAddress::new(Some(&a.display_name), &a.email),
        None => draft.to.first().cloned()
            .unwrap_or_else(|| EmailAddress::new(None, "hato@localhost")),
    };
    let snippet: String = draft.body_markdown.replace(['\n', '\r'], " ").chars().take(140).collect();
    let thread_id = draft.in_reply_to.as_ref().map_or_else(|| id.0.clone(), |r| r.0.clone());
    let summary = MessageSummary {
        id: id.clone(), thread_id: ThreadId::new(thread_id),
        account_id: draft.account_id.clone(), folder_id, from,
        to: draft.to.clone(), cc: draft.cc.clone(), subject: draft.subject.clone(),
        snippet, sent_at_epoch: now, display_time: "刚刚".to_owned(),
        size_bytes: raw_len as u64, is_read: true, is_starred: false,
        has_attachments: !draft.attachments.is_empty(), thread_count: 1,
        tags: Vec::new(),
        pgp: if draft.pgp_encrypt { PgpStatus::Encrypted } else { PgpStatus::None },
    };
    MessageDetail {
        summary, body_text: draft.body_markdown.clone(), body_html: None,
        headers: vec![("Subject".to_owned(), draft.subject.clone())],
        attachments: draft.attachments.clone(),
        blocked_remote_images: 0, quoted_history_count: 0, quoted_preview: None,
    }
}
