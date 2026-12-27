use hato_domain::{FolderId, MessageId, RemoteMessageRef, TagId};
use rusqlite::{params, OptionalExtension};

use crate::{MailStore, StoreError};

impl MailStore {
    /// Mark a message as read or unread locally, preserving the choice across re-imports.
    pub fn set_read(&self, id: &MessageId, is_read: bool) -> Result<(), StoreError> {
        set_read(&self.conn, id, is_read)
    }

    /// Apply a reader action atomically, queuing changed server originals for upload.
    pub fn set_read_group(
        &self,
        first: &MessageId,
        copies: &[MessageId],
        is_read: bool,
    ) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        for id in std::iter::once(first).chain(copies) {
            let previous = tx.query_row(
                "SELECT is_read FROM messages WHERE id = ?1", [id.as_str()], |row| row.get::<_, bool>(0),
            ).optional()?.ok_or_else(|| StoreError::NotFound(format!("message {id}")))?;
            if previous == is_read {
                continue;
            }
            set_read(&tx, id, is_read)?;
            if RemoteMessageRef::from_id(id).is_some() {
                tx.execute(
                    "INSERT OR REPLACE INTO pending_read_changes (message_id, is_read)
                     SELECT m.id, m.is_read FROM messages m JOIN accounts a ON a.id = m.account_id
                     WHERE m.id = ?1 AND a.server_config_json IS NOT NULL",
                    [id.as_str()],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Toggle the starred flag of a message.
    pub fn set_starred(&self, id: &MessageId, is_starred: bool) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE messages SET is_starred = ?1 WHERE id = ?2",
            params![flag(is_starred), id.as_str()],
        )?;
        ensure_changed(changed, "message", id.as_str())
    }

    /// Move a message to another folder.
    pub fn move_to_folder(
        &self,
        id: &MessageId,
        folder_id: &FolderId,
    ) -> Result<(), StoreError> {
        ensure_row_exists(self, "folders", folder_id.as_str(), "folder")?;
        let changed = self.conn.execute(
            "UPDATE messages SET folder_id = ?1 WHERE id = ?2",
            params![folder_id.as_str(), id.as_str()],
        )?;
        ensure_changed(changed, "message", id.as_str())
    }

    /// Attach a tag to a message. Re-adding an existing tag is a no-op.
    pub fn add_tag(&self, id: &MessageId, tag_id: &TagId) -> Result<(), StoreError> {
        ensure_row_exists(self, "messages", id.as_str(), "message")?;
        ensure_row_exists(self, "tags", tag_id.as_str(), "tag")?;
        self.conn.execute(
            "INSERT OR IGNORE INTO message_tags (message_id, tag_id) VALUES (?1, ?2)",
            params![id.as_str(), tag_id.as_str()],
        )?;
        Ok(())
    }

    /// Delete a message, its tags/attachments, and its FTS5 entry.
    ///
    /// Deleting an unknown id succeeds without error.
    pub fn delete_message(&self, id: &MessageId) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM messages_fts WHERE message_id = ?1",
            params![id.as_str()],
        )?;
        tx.execute(
            "DELETE FROM messages WHERE id = ?1",
            params![id.as_str()],
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn set_read(conn: &rusqlite::Connection, id: &MessageId, is_read: bool) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE messages SET is_read = ?1, local_read = ?1 WHERE id = ?2",
        params![flag(is_read), id.as_str()],
    )?;
    ensure_changed(changed, "message", id.as_str())
}

fn flag(value: bool) -> i64 {
    if value { 1 } else { 0 }
}

fn ensure_changed(changed: usize, what: &str, id: &str) -> Result<(), StoreError> {
    if changed == 0 {
        Err(StoreError::NotFound(format!("{what} {id}")))
    } else {
        Ok(())
    }
}

fn ensure_row_exists(
    store: &MailStore,
    table: &str,
    id: &str,
    what: &str,
) -> Result<(), StoreError> {
    let sql = format!("SELECT 1 FROM {table} WHERE id = ?1");
    let found: Option<i64> = store
        .conn
        .query_row(&sql, params![id], |row| row.get(0))
        .optional()?;
    if found.is_some() {
        Ok(())
    } else {
        Err(StoreError::NotFound(format!("{what} {id}")))
    }
}
