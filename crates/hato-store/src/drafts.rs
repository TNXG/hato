use hato_domain::{AttachmentMeta, Draft};
use rusqlite::{params, Row};

use crate::convert::{decode_addresses, encode_addresses};
use crate::{MailStore, StoreError};

fn row_to_draft(row: &Row<'_>) -> Result<Draft, StoreError> {
    let to_json: String = row.get(3)?;
    let cc_json: String = row.get(4)?;
    let bcc_json: String = row.get(5)?;
    let attachments_json: String = row.get(11)?;
    let attachments: Vec<AttachmentMeta> = serde_json::from_str(&attachments_json)?;
    Ok(Draft {
        id: row.get(0)?,
        account_id: row.get::<_, String>(1)?.into(),
        in_reply_to: row.get::<_, Option<String>>(2)?.map(Into::into),
        to: decode_addresses(&to_json)?,
        cc: decode_addresses(&cc_json)?,
        bcc: decode_addresses(&bcc_json)?,
        subject: row.get(6)?,
        body_markdown: row.get(7)?,
        quoted_original: row.get(8)?,
        pgp_encrypt: row.get::<_, i64>(9)? != 0,
        pgp_sign: row.get::<_, i64>(10)? != 0,
        attachments,
    })
}

impl MailStore {
    /// Insert or replace a draft after validating its structure.
    pub fn save_draft(&self, draft: &Draft) -> Result<(), StoreError> {
        draft.validate()?;
        let to_json = encode_addresses(&draft.to)?;
        let cc_json = encode_addresses(&draft.cc)?;
        let bcc_json = encode_addresses(&draft.bcc)?;
        let attachments_json = serde_json::to_string(&draft.attachments)?;
        let in_reply_to = draft.in_reply_to.as_ref().map(|id| id.as_str());
        self.conn.execute(
            "INSERT INTO drafts (
                 id, account_id, in_reply_to, to_json, cc_json, bcc_json,
                 subject, body_markdown, quoted_original, pgp_encrypt,
                 pgp_sign, attachments_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                 account_id = excluded.account_id,
                 in_reply_to = excluded.in_reply_to,
                 to_json = excluded.to_json,
                 cc_json = excluded.cc_json,
                 bcc_json = excluded.bcc_json,
                 subject = excluded.subject,
                 body_markdown = excluded.body_markdown,
                 quoted_original = excluded.quoted_original,
                 pgp_encrypt = excluded.pgp_encrypt,
                 pgp_sign = excluded.pgp_sign,
                 attachments_json = excluded.attachments_json",
            params![
                draft.id,
                draft.account_id.as_str(),
                in_reply_to,
                to_json,
                cc_json,
                bcc_json,
                draft.subject,
                draft.body_markdown,
                draft.quoted_original,
                i64::from(draft.pgp_encrypt),
                i64::from(draft.pgp_sign),
                attachments_json,
            ],
        )?;
        Ok(())
    }

    /// List drafts in insertion order.
    pub fn list_drafts(&self) -> Result<Vec<Draft>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, account_id, in_reply_to, to_json, cc_json, bcc_json, \
                    subject, body_markdown, quoted_original, pgp_encrypt, \
                    pgp_sign, attachments_json \
             FROM drafts ORDER BY rowid ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut drafts = Vec::new();
        while let Some(row) = rows.next()? {
            drafts.push(row_to_draft(row)?);
        }
        Ok(drafts)
    }
}
