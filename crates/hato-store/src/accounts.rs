use hato_domain::{Account, AccountId, Folder, FolderKind};
use rusqlite::{params, OptionalExtension};

use crate::convert::{to_i64, to_u64};
use crate::{MailStore, StoreError};

const DEFAULT_FOLDERS: [(FolderKind, &str); 6] = [
    (FolderKind::Inbox, "Inbox"),
    (FolderKind::Starred, "Starred"),
    (FolderKind::Drafts, "Drafts"),
    (FolderKind::Sent, "Sent"),
    (FolderKind::Archive, "Archive"),
    (FolderKind::Trash, "Trash"),
];

impl MailStore {
    /// Insert or replace an account, validating its fields and server config.
    pub fn upsert_account(&self, account: &Account) -> Result<(), StoreError> {
        account.validate()?;
        let server_json = match &account.server {
            Some(server) => Some(serde_json::to_string(server)?),
            None => None,
        };
        self.conn.execute(
            "INSERT INTO accounts (
                 id, display_name, email, protocol, signature, server_config_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                 display_name = excluded.display_name,
                 email = excluded.email,
                 protocol = excluded.protocol,
                 signature = excluded.signature,
                 server_config_json = excluded.server_config_json",
            params![
                account.id.as_str(),
                account.display_name,
                account.email,
                account.protocol.as_str(),
                account.signature,
                server_json,
            ],
        )?;
        Ok(())
    }

    /// Delete an account and all of its folders, messages, and sync cursors.
    ///
    /// Deleting an unknown id succeeds without error.
    pub fn delete_account(&self, id: &AccountId) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM messages_fts WHERE message_id IN (
                 SELECT m.id FROM messages m
                 WHERE m.account_id = ?1
                    OR m.folder_id IN (SELECT f.id FROM folders f WHERE f.account_id = ?1)
             )",
            params![id.as_str()],
        )?;
        tx.execute(
            "DELETE FROM messages WHERE account_id = ?1
             OR folder_id IN (SELECT id FROM folders WHERE account_id = ?1)",
            params![id.as_str()],
        )?;
        tx.execute(
            "DELETE FROM folders WHERE account_id = ?1",
            params![id.as_str()],
        )?;
        tx.execute(
            "DELETE FROM sync_cursors WHERE account_id = ?1",
            params![id.as_str()],
        )?;
        tx.execute(
            "DELETE FROM accounts WHERE id = ?1",
            params![id.as_str()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Insert or replace a folder in sidebar order.
    pub fn upsert_folder(&self, folder: &Folder) -> Result<(), StoreError> {
        folder.validate()?;
        let account_id = folder.account_id.as_ref().map(AccountId::as_str);
        self.conn.execute(
            "INSERT INTO folders (id, account_id, name, kind, sort_order)
             VALUES (
                 ?1, ?2, ?3, ?4,
                 COALESCE((SELECT MAX(sort_order) + 1 FROM folders), 0)
             )
             ON CONFLICT(id) DO UPDATE SET
                 account_id = excluded.account_id,
                 name = excluded.name,
                 kind = excluded.kind",
            params![
                folder.id.as_str(),
                account_id,
                folder.name,
                folder.kind.as_str(),
            ],
        )?;
        Ok(())
    }

    /// Ensure the six default folders exist for an account with no messages.
    ///
    /// Existing folders with matching ids keep their current names and order.
    pub fn ensure_default_folders(&self, account_id: &AccountId) -> Result<(), StoreError> {
        let exists: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM accounts WHERE id = ?1",
                params![account_id.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(StoreError::NotFound(format!("account {account_id}")));
        }
        let tx = self.conn.unchecked_transaction()?;
        for (index, (kind, name)) in DEFAULT_FOLDERS.iter().enumerate() {
            let folder_id = default_folder_id(account_id, *kind);
            let sort_order = i64::try_from(index).unwrap_or(i64::MAX);
            tx.execute(
                "INSERT OR IGNORE INTO folders (id, account_id, name, kind, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    folder_id,
                    account_id.as_str(),
                    name,
                    kind.as_str(),
                    sort_order,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Load the sync cursor `(uid_validity, last_uid, highest_modseq)`.
    pub fn load_sync_cursor(
        &self,
        account_id: &AccountId,
        folder: &str,
    ) -> Result<Option<(u64, u64, u64)>, StoreError> {
        let row: Option<(i64, i64, i64)> = self
            .conn
            .query_row(
                "SELECT uid_validity, last_uid, highest_modseq FROM sync_cursors \
                 WHERE account_id = ?1 AND folder_name = ?2",
                params![account_id.as_str(), folder],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        Ok(row.map(|(validity, uid, modseq)| {
            (to_u64(validity), to_u64(uid), to_u64(modseq))
        }))
    }

    /// Load all exact mailbox cursors for an account before background discovery.
    pub fn list_sync_cursors(
        &self,
        account_id: &AccountId,
    ) -> Result<Vec<(String, (u64, u64, u64))>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT folder_name, uid_validity, last_uid, highest_modseq \
             FROM sync_cursors WHERE account_id = ?1",
        )?;
        let rows = stmt.query_map(params![account_id.as_str()], |row| {
            Ok((row.get::<_, String>(0)?, (
                to_u64(row.get(1)?), to_u64(row.get(2)?), to_u64(row.get(3)?),
            )))
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(StoreError::from)
    }

    /// Insert or replace the sync cursor for an account/folder pair.
    pub fn save_sync_cursor(
        &self,
        account_id: &AccountId,
        folder: &str,
        uid_validity: u64,
        last_uid: u64,
        highest_modseq: u64,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO sync_cursors (
                 account_id, folder_name, uid_validity, last_uid, highest_modseq
             ) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(account_id, folder_name) DO UPDATE SET
                 uid_validity = excluded.uid_validity,
                 last_uid = excluded.last_uid,
                 highest_modseq = excluded.highest_modseq",
            params![
                account_id.as_str(),
                folder,
                to_i64(uid_validity),
                to_i64(last_uid),
                to_i64(highest_modseq),
            ],
        )?;
        Ok(())
    }
}

fn default_folder_id(account_id: &AccountId, kind: FolderKind) -> String {
    format!("{}-{}", account_id.as_str(), kind.as_str())
}
