#![forbid(unsafe_code)]
//! Controller bridging `hato_ui::AppState` and the store, filters, protocol, and MIME builder.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use hato_domain::{
    FilterTab, FolderId, FolderKind, MessageDetail, MessageId, MessageSummary, SyncState,
};
use hato_filter::{BatchApplyReport, FilterError};
use hato_proto::{LocalMaildirBackend, MailBackend, ProtoError, SyncCursor};
use hato_secret::{FileSecretStore, MemorySecretStore, SecretError, SecretStore};
use hato_store::{MailStore, StoreError};
use hato_ui::model::state::MessageCopies;
use hato_ui::{AppState, Route, UiEffect};

use crate::sync_worker::SyncWorker;

/// Result of importing a directory of `.eml` files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOutcome {
    pub imported: usize,
    pub report: BatchApplyReport,
}

/// Errors surfaced by controller operations.
#[derive(Debug)]
pub enum ControllerError {
    Store(StoreError),
    Filter(FilterError),
    Proto(ProtoError),
    Secret(SecretError),
    Message(String),
}

impl fmt::Display for ControllerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(err) => err.fmt(f),
            Self::Filter(err) => err.fmt(f),
            Self::Proto(err) => err.fmt(f),
            Self::Secret(err) => err.fmt(f),
            Self::Message(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ControllerError {}
impl From<StoreError> for ControllerError {
    fn from(err: StoreError) -> Self { Self::Store(err) }
}
impl From<FilterError> for ControllerError {
    fn from(err: FilterError) -> Self { Self::Filter(err) }
}
impl From<ProtoError> for ControllerError {
    fn from(err: ProtoError) -> Self { Self::Proto(err) }
}
impl From<SecretError> for ControllerError {
    fn from(err: SecretError) -> Self { Self::Secret(err) }
}

/// Owns the mail store, local `.eml` backend, and background sync worker.
pub struct HatoController {
    pub(crate) store: MailStore,
    pub(crate) backend: Option<LocalMaildirBackend>,
    pub(crate) cursor: SyncCursor,
    pub(crate) worker: SyncWorker,
    pub(crate) read_push_requested: bool,
    pub(crate) read_pushes_in_flight: usize,
}

impl HatoController {
    /// Open (or create) the database at `path` with zero seeded accounts or messages.
    pub fn open(path: &Path) -> Result<Self, ControllerError> {
        let store = MailStore::open(path)?;
        let secret: Arc<dyn SecretStore> = if path.as_os_str() == ":memory:" {
            Arc::new(MemorySecretStore::new())
        } else {
            Arc::new(FileSecretStore::open(&secret_dir(path))?)
        };
        Self::from_store(store, secret)
    }

    /// Open a transient in-memory database with zero seeded accounts or messages.
    pub fn open_in_memory() -> Result<Self, ControllerError> {
        let store = MailStore::open_in_memory()?;
        let secret: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::new());
        Self::from_store(store, secret)
    }

    fn from_store(store: MailStore, secret: Arc<dyn SecretStore>) -> Result<Self, ControllerError> {
        let worker = SyncWorker::new(secret).map_err(|error| {
            ControllerError::Message(format!("failed to start sync runtime: {error}"))
        })?;
        Ok(Self {
            store, backend: None, cursor: SyncCursor::initial(), worker,
            read_push_requested: true, read_pushes_in_flight: 0,
        })
    }

    /// Borrow the underlying store.
    pub fn store(&self) -> &MailStore { &self.store }

    fn load_catalog(&self, state: &mut AppState) -> Result<(), ControllerError> {
        state.accounts = self.store.list_accounts()?;
        state.folders = self.store.list_folders()?;
        state.tags = self.store.list_tags()?;
        state.rules = self.store.list_rules()?;
        let messages = self.store.list_messages(None, None, FilterTab::All, "")?;
        let adjacent = self.store.adjacent_duplicate_candidates()?;
        state.duplicate_members.clear();
        state.messages = collapse_duplicates(messages, adjacent, &mut state.duplicate_members);
        Ok(())
    }

    /// Build the initial UI state: onboarding when no accounts exist, mail otherwise.
    ///
    /// Settings are loaded only here; later refreshes replace mail data so unsaved UI
    /// preferences waiting in the effect queue are never overwritten.
    pub fn hydrate(&self) -> Result<AppState, ControllerError> {
        let settings = self.store.load_settings()?;
        let mut state = AppState::with_settings(settings);
        self.load_catalog(&mut state)?;
        if state.accounts.is_empty() {
            state.active_route = Route::Onboarding;
            state.onboarding.can_cancel = false;
            state.sync_state = SyncState::Idle;
            state.selected_folder = None;
            state.clear_selected_message();
            return Ok(state);
        }
        state.active_route = Route::Mail;
        self.select_default(&mut state)?;
        Ok(state)
    }

    /// Open the first Inbox message (or the first message overall) in the initial reader.
    pub(crate) fn select_default(&self, state: &mut AppState) -> Result<(), ControllerError> {
        let inbox = state
            .folders
            .iter()
            .find(|folder| folder.kind == FolderKind::Inbox)
            .map(|folder| folder.id.clone());
        let first = inbox
            .as_ref()
            .and_then(|id| state.messages.iter().find(|m| &m.folder_id == id))
            .or_else(|| state.messages.first())
            .map(|message| message.id.clone());
        state.selected_folder = inbox;
        if let Some(id) = first {
            if self.open_message(state, &id)? {
                state.folders = self.store.list_folders()?;
            }
        } else {
            state.clear_selected_message();
        }
        Ok(())
    }

    pub fn refresh(&self, state: &mut AppState) -> Result<(), ControllerError> {
        self.load_catalog(state)?;
        if state.read_sync_error.is_some() && !self.store.has_pending_read_changes()? {
            state.read_sync_error = None;
        }
        if let Some(selected) = &state.selected_message {
            state.selected_message = self.display_message(state, &selected.summary.id)?;
        }
        if let Some(folder) = &state.selected_folder
            && !state.folders.iter().any(|candidate| &candidate.id == folder)
        {
            state.selected_folder = None;
        }
        if let Some(rule_id) = &state.selected_rule_id
            && !state.rules.iter().any(|rule| &rule.id == rule_id)
        {
            state.selected_rule_id = state.rules.first().map(|rule| rule.id.clone());
        }
        Ok(())
    }

    pub fn import_eml(&mut self, dir: &Path) -> Result<ImportOutcome, ControllerError> {
        let backend = LocalMaildirBackend::open(dir)?;
        let batch = backend.sync_delta(&SyncCursor::initial())?;
        for message in &batch.added {
            self.store.upsert_message(message)?;
        }
        let inbox = FolderId::from("inbox");
        let has_inbox = self.store.list_folders()?.iter().any(|folder| folder.id == inbox);
        let scope = has_inbox.then_some(&inbox);
        let report = hato_filter::run_rules_on_folder(&self.store, scope)?;
        let imported = batch.added.len();
        self.cursor = batch.next_cursor;
        self.backend = Some(backend);
        Ok(ImportOutcome { imported, report })
    }

    pub fn drain_effects(&mut self, state: &mut AppState) -> Result<usize, ControllerError> {
        let effects = state.drain_effects();
        if effects.is_empty() {
            return Ok(0);
        }
        for effect in &effects {
            self.apply_effect(state, effect)?;
        }
        self.refresh(state)?;
        Ok(effects.len())
    }

    pub fn apply_effect(
        &mut self,
        state: &mut AppState,
        effect: &UiEffect,
    ) -> Result<(), ControllerError> {
        match effect {
            UiEffect::SelectMessage(id) => {
                self.read_push_requested |= self.open_message(state, id)?;
            }
            UiEffect::ToggleRead(id) => {
                let row = display_row(state, id).ok_or_else(|| message_not_found(id))?;
                let (id, read) = (row.id.clone(), row.is_unread());
                self.set_display_read(state, &id, read)?;
                self.read_push_requested = true;
            }
            UiEffect::ToggleStar(id) => {
                let starred = self.message(id)?.summary.is_starred;
                self.store.set_starred(id, !starred)?;
            }
            UiEffect::ArchiveMessage(id) => {
                let folder = self.folder_id(FolderKind::Archive, "archive")?;
                self.store.move_to_folder(id, &folder)?;
                self.clear_if_selected(state, id);
            }
            UiEffect::DeleteMessage(id) => {
                self.store.delete_message(id)?;
                self.clear_if_selected(state, id);
            }
            UiEffect::SendDraft(draft) => self.send_draft(state, draft)?,
            UiEffect::SaveDraft(draft) => {
                self.store.save_draft(draft)?;
                state.status_notice = Some("草稿已保存".to_owned());
            }
            UiEffect::SaveRule(rule) => {
                self.store.upsert_rule(rule)?;
                state.select_rule(rule.id.clone());
            }
            UiEffect::DeleteRule(id) => self.store.delete_rule(id)?,
            UiEffect::RunRulesNow => {
                let folder = match &state.selected_folder {
                    Some(folder) => Some(folder.clone()),
                    None => self.folder_id(FolderKind::Inbox, "inbox").ok(),
                };
                let report = hato_filter::run_rules_on_folder(&self.store, folder.as_ref())?;
                state.status_notice = Some(format!(
                    "已处理 {} 封，命中 {} 条规则",
                    report.matched_messages, report.rule_hits
                ));
            }
            UiEffect::SaveSettings => self.store.save_settings(&state.settings)?,
            UiEffect::RefreshInbox => self.refresh_inbox(state)?,
            UiEffect::LoginWithPassword(submission) => {
                state.sync_state = SyncState::Connecting;
                self.worker.start_password_login(submission.clone());
            }
            UiEffect::StartOAuth2Login(submission) => {
                state.sync_state = SyncState::Connecting;
                self.worker.start_oauth2_login(
                    submission.clone(),
                    state.settings.oauth_sync_preference,
                );
            }
            UiEffect::CancelOAuth2Login => {
                self.worker.cancel_oauth2();
                state.sync_state = SyncState::Idle;
            }
            UiEffect::RemoveAccount(id) => self.remove_account(state, id)?,
            UiEffect::SyncAccount(id) => self.sync_account_by_id(state, id)?,
        }
        Ok(())
    }

    fn open_message(&self, state: &mut AppState, id: &MessageId) -> Result<bool, ControllerError> {
        let mut detail = self.display_message(state, id)?.ok_or_else(|| message_not_found(id))?;
        let was_unread = detail.summary.is_unread();
        if was_unread {
            self.set_display_read(state, &detail.summary.id, true)?;
            detail.summary.is_read = true;
        }
        state.select_message(detail);
        Ok(was_unread)
    }

    fn display_message(
        &self,
        state: &AppState,
        id: &MessageId,
    ) -> Result<Option<MessageDetail>, ControllerError> {
        let row = display_row(state, id);
        let mut detail = self.store.get_message(row.map_or(id, |row| &row.id))?;
        if let (Some(detail), Some(row)) = (&mut detail, row) {
            detail.summary.thread_count = row.thread_count;
            detail.summary.is_read = row.is_read;
        }
        Ok(detail)
    }

    fn set_display_read(
        &self,
        state: &mut AppState,
        id: &MessageId,
        read: bool,
    ) -> Result<(), ControllerError> {
        if let Some(group) = state.duplicate_members.get_mut(id) {
            self.store.set_read_group(id, &group.older, read)?;
            group.unread_count = if read { 0 } else { group.older.len() as u32 + 1 };
        } else {
            self.store.set_read_group(id, &[], read)?;
        }
        if let Some(row) = state.messages.iter_mut().find(|row| &row.id == id) {
            row.is_read = read;
        }
        if let Some(detail) = state.selected_message.as_mut().filter(|detail| &detail.summary.id == id) {
            detail.summary.is_read = read;
        }
        Ok(())
    }

    pub(crate) fn message(&self, id: &MessageId) -> Result<MessageDetail, ControllerError> {
        self.store.get_message(id)?.ok_or_else(|| message_not_found(id))
    }

    pub(crate) fn folder_id(
        &self,
        kind: FolderKind,
        fallback: &str,
    ) -> Result<FolderId, ControllerError> {
        let folders = self.store.list_folders()?;
        Ok(folders.into_iter()
            .find(|folder| folder.kind == kind)
            .map_or_else(|| FolderId::from(fallback), |folder| folder.id))
    }

    pub(crate) fn clear_if_selected(&self, state: &mut AppState, id: &MessageId) {
        let selected = state.selected_message.as_ref().is_some_and(|d| &d.summary.id == id);
        if selected {
            state.clear_selected_message();
        }
    }
}

fn display_row<'a>(state: &'a AppState, id: &MessageId) -> Option<&'a MessageSummary> {
    state.messages.iter().find(|row| &row.id == id).or_else(|| {
        let (first, _) = state.duplicate_members.iter().find(|(_, group)| group.older.contains(id))?;
        state.messages.iter().find(|row| &row.id == first)
    })
}

fn collapse_duplicates(
    messages: Vec<MessageSummary>,
    mut adjacent: HashMap<MessageId, MessageId>,
    groups: &mut HashMap<MessageId, MessageCopies>,
) -> Vec<MessageSummary> {
    if adjacent.is_empty() {
        return messages;
    }

    let mut rows: Vec<MessageSummary> = Vec::with_capacity(messages.len());
    let mut next_in_group = HashMap::<MessageId, usize>::new();
    for message in messages {
        let next = adjacent.remove(&message.id);
        let index = next_in_group.remove(&message.id).filter(|&i| {
            // Keep separately tagged or starred originals visible and independently actionable.
            rows[i].tags == message.tags && rows[i].is_starred == message.is_starred
        });
        let index = if let Some(i) = index {
            let row = &mut rows[i];
            row.thread_count = row.thread_count.saturating_add(1);
            let unread = u32::from(message.is_unread());
            if let Some(group) = groups.get_mut(&row.id) {
                group.older.push(message.id);
                group.unread_count += unread;
            } else {
                groups.insert(row.id.clone(), MessageCopies {
                    older: vec![message.id],
                    unread_count: u32::from(row.is_unread()) + unread,
                });
            }
            row.is_read &= message.is_read;
            i
        } else {
            let i = rows.len();
            rows.push(message);
            i
        };

        if let Some(next) = next {
            next_in_group.insert(next, index);
        }
    }
    rows
}

fn message_not_found(id: &MessageId) -> ControllerError {
    ControllerError::Message(format!("message not found: {id}"))
}

fn secret_dir(db_path: &Path) -> PathBuf {
    let name = db_path.file_name().and_then(|name| name.to_str()).unwrap_or("hato.db");
    db_path.with_file_name(format!("{name}.secrets"))
}
