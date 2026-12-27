use hato_domain::{AccountId, MessageId};
use rusqlite::{OptionalExtension, params};

use crate::{MailStore, StoreError};

/// A local read change awaiting confirmation from the message's server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingReadChange {
    pub sequence: i64,
    pub account_id: AccountId,
    pub message_id: MessageId,
    pub is_read: bool,
}

impl MailStore {
    /// Current outstanding changes in user-action order.
    pub fn pending_read_changes(&self) -> Result<Vec<PendingReadChange>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT p.sequence, m.account_id, p.message_id, p.is_read
             FROM pending_read_changes p JOIN messages m ON m.id = p.message_id
             ORDER BY p.sequence",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(PendingReadChange {
                sequence: row.get(0)?,
                account_id: AccountId::new(row.get::<_, String>(1)?),
                message_id: MessageId::new(row.get::<_, String>(2)?),
                is_read: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn has_pending_read_changes(&self) -> Result<bool, StoreError> {
        Ok(self.conn.query_row("SELECT EXISTS(SELECT 1 FROM pending_read_changes)", [], |row| row.get(0))?)
    }

    /// Retire only the exact operations acknowledged by the server, not newer toggles.
    /// The result indicates whether a visible flag changed (e.g. two Gmail labels of one message).
    pub fn confirm_read_changes(&self, confirmed: &[(i64, bool)]) -> Result<bool, StoreError> {
        if confirmed.is_empty() {
            return Ok(false);
        }
        let tx = self.conn.unchecked_transaction()?;
        let mut changed = false;
        {
            let mut remove = tx.prepare(
                "DELETE FROM pending_read_changes WHERE sequence = ?1 RETURNING message_id, is_read",
            )?;
            let mut clear = tx.prepare(
                "UPDATE messages SET is_read = ?1, local_read = NULL WHERE id = ?2 AND local_read = ?3",
            )?;
            for &(sequence, read) in confirmed {
                let retired = remove.query_row([sequence], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
                }).optional()?;
                if let Some((id, requested)) = retired {
                    let updated = clear.execute(params![read, id, requested])?;
                    changed |= updated != 0 && read != requested;
                }
            }
        }
        tx.commit()?;
        Ok(changed)
    }
}
