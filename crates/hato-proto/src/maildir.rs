//! Real filesystem maildir backend: reads `.eml` files from a directory and
//! writes submitted RFC 5322 messages into `<root>/sent/`.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use hato_domain::{AccountId, EmailAddress, FolderId, MessageDetail, MessageId};

use crate::backend::{DeltaBatch, MailBackend, ProtoError, SyncCursor};

mod convert;
mod date;

use convert::detail_from_bytes;

const UID_VALIDITY: u64 = 1;

#[derive(Debug, Default)]
struct SyncState {
    uid_to_id: BTreeMap<u64, MessageId>,
    modseq: u64,
    next_write_seq: u64,
}

/// Local directory-backed backend implementing [`MailBackend`].
///
/// Files directly under `root` with an `.eml` extension are scanned in
/// filename order and assigned UIDs starting at 1. Sent messages are written
/// as unique `.eml` files under `root/sent/`.
#[derive(Debug)]
pub struct LocalMaildirBackend {
    root: PathBuf,
    sent_dir: PathBuf,
    account_id: AccountId,
    folder_id: FolderId,
    state: Mutex<SyncState>,
}

impl LocalMaildirBackend {
    /// Create a backend rooted at `root` without touching the filesystem.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let sent_dir = root.join("sent");
        Self {
            root,
            sent_dir,
            account_id: AccountId::new("local"),
            folder_id: FolderId::new("inbox"),
            state: Mutex::new(SyncState::default()),
        }
    }

    /// Create a backend rooted at `root` and ensure `root/` and `root/sent/` exist.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, ProtoError> {
        let backend = Self::new(root);
        backend.ensure_dirs()?;
        Ok(backend)
    }

    /// Override the account identifier stamped onto imported messages.
    pub fn with_account(mut self, account_id: impl Into<AccountId>) -> Self {
        self.account_id = account_id.into();
        self
    }

    /// Override the folder identifier stamped onto imported messages.
    pub fn with_folder(mut self, folder_id: impl Into<FolderId>) -> Self {
        self.folder_id = folder_id.into();
        self
    }

    /// Directory scanned for incoming `.eml` files.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Directory where sent messages are written.
    pub fn sent_dir(&self) -> &Path {
        &self.sent_dir
    }

    /// Account identifier applied to imported messages.
    pub fn account_id(&self) -> &AccountId {
        &self.account_id
    }

    /// Folder identifier applied to imported messages.
    pub fn folder_id(&self) -> &FolderId {
        &self.folder_id
    }

    /// Parse a single `.eml` file into a [`MessageDetail`].
    pub fn load_message(&self, path: &Path) -> Result<MessageDetail, ProtoError> {
        let raw = fs::read(path)?;
        let stem = file_stem(path);
        let id = self.message_id(&stem);
        detail_from_bytes(id, self.account_id.clone(), self.folder_id.clone(), &raw)
    }

    fn ensure_dirs(&self) -> Result<(), ProtoError> {
        fs::create_dir_all(&self.root)?;
        fs::create_dir_all(&self.sent_dir)?;
        Ok(())
    }

    fn message_id(&self, stem: &str) -> MessageId {
        MessageId::new(format!("{}:{stem}", self.account_id))
    }

    fn lock_state(&self) -> Result<std::sync::MutexGuard<'_, SyncState>, ProtoError> {
        self.state
            .lock()
            .map_err(|_| ProtoError::InvalidInput("maildir state lock poisoned".to_owned()))
    }

    fn scan_eml_files(&self) -> Result<Vec<PathBuf>, ProtoError> {
        let mut files = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let path = entry.path();
            let is_eml = path
                .extension()
                .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case("eml"));
            if path.is_file() && is_eml {
                files.push(path);
            }
        }
        files.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
        Ok(files)
    }

    fn next_sequence(&self) -> Result<u64, ProtoError> {
        let mut state = self.lock_state()?;
        state.next_write_seq += 1;
        Ok(state.next_write_seq)
    }
}

impl MailBackend for LocalMaildirBackend {
    fn sync_delta(&self, cursor: &SyncCursor) -> Result<DeltaBatch, ProtoError> {
        self.ensure_dirs()?;
        let files = self.scan_eml_files()?;
        let mut current: BTreeMap<u64, MessageId> = BTreeMap::new();
        for (index, path) in files.iter().enumerate() {
            let uid = index as u64 + 1;
            let stem = file_stem(path);
            current.insert(uid, self.message_id(&stem));
        }
        let mut state = self.lock_state()?;
        let resync = cursor.uid_validity != UID_VALIDITY;
        let has_previous = !state.uid_to_id.is_empty();
        let mut added_uids = Vec::new();
        for (uid, id) in &current {
            let is_new = resync
                || *uid > cursor.last_uid
                || (has_previous && state.uid_to_id.get(uid) != Some(id));
            if is_new {
                added_uids.push((*uid, id.clone()));
            }
        }
        let mut added = Vec::with_capacity(added_uids.len());
        for (uid, id) in added_uids {
            let path = &files[(uid - 1) as usize];
            let raw = fs::read(path)?;
            let detail =
                detail_from_bytes(id, self.account_id.clone(), self.folder_id.clone(), &raw)?;
            added.push(detail);
        }
        let mut removed = Vec::new();
        if has_previous {
            let alive: HashSet<&MessageId> = current.values().collect();
            for previous in state.uid_to_id.values() {
                if !alive.contains(previous) {
                    removed.push(previous.clone());
                }
            }
        }
        let last_uid = current.keys().next_back().copied().unwrap_or(0);
        let highest_modseq = state
            .modseq
            .max(last_uid)
            .max(current.len() as u64)
            .max(cursor.highest_modseq);
        let next_cursor = SyncCursor {
            uid_validity: UID_VALIDITY,
            last_uid,
            highest_modseq,
        };
        state.uid_to_id = current;
        state.modseq = highest_modseq;
        Ok(DeltaBatch {
            added,
            removed,
            next_cursor,
        })
    }

    fn send_raw_message(
        &self,
        from: &str,
        recipients: &[String],
        raw_rfc5322: &str,
    ) -> Result<String, ProtoError> {
        validate_address(from)?;
        if recipients.is_empty() {
            return Err(ProtoError::InvalidInput(
                "at least one recipient is required".to_owned(),
            ));
        }
        for recipient in recipients {
            validate_address(recipient)?;
        }
        if raw_rfc5322.trim().is_empty() {
            return Err(ProtoError::InvalidInput(
                "raw RFC 5322 message is empty".to_owned(),
            ));
        }
        self.ensure_dirs()?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let (stem, path) = loop {
            let sequence = self.next_sequence()?;
            let candidate = format!("sent-{nanos}-{sequence:04}");
            let path = self.sent_dir.join(format!("{candidate}.eml"));
            if !path.exists() {
                break (candidate, path);
            }
        };
        fs::write(&path, raw_rfc5322.as_bytes())?;
        Ok(stem)
    }
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "message".to_owned())
}

fn validate_address(raw: &str) -> Result<String, ProtoError> {
    let trimmed = raw.trim();
    let candidate = match (trimmed.rfind('<'), trimmed.rfind('>')) {
        (Some(start), Some(end)) if start < end => trimmed[start + 1..end].trim(),
        _ => trimmed,
    };
    EmailAddress::new(None, candidate)
        .validate()
        .map(|()| candidate.to_owned())
        .map_err(|_| ProtoError::InvalidAddress(raw.to_owned()))
}
