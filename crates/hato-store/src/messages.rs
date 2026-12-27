use std::collections::HashMap;

use hato_domain::{
    AttachmentMeta, FilterTab, FolderId, MessageDetail, MessageId, MessageSummary, TagId,
};
use rusqlite::{params, types::Value, Connection, OptionalExtension};

use crate::convert::{
    encode_addresses, pgp_parts, recipient_text, row_to_summary, sender_text, to_i64, to_u32,
    to_u64, MESSAGE_COLUMNS,
};
use crate::fts::{self, SearchMode};
use crate::{MailStore, StoreError};

impl MailStore {
    /// List message summaries, newest first.
    ///
    /// `folder` restricts to a folder; the virtual `starred` folder matches
    /// starred messages across all folders. `tag` and `tab` further narrow the
    /// result. A non-empty `search_query` runs through SQLite FTS5 (or the
    /// `LIKE` fallback for queries shorter than three characters).
    pub fn list_messages(
        &self,
        folder: Option<&FolderId>,
        tag: Option<&TagId>,
        tab: FilterTab,
        search_query: &str,
    ) -> Result<Vec<MessageSummary>, StoreError> {
        let mut sql = format!("SELECT {MESSAGE_COLUMNS} FROM messages m");
        let mut clauses: Vec<String> = Vec::new();
        let mut args: Vec<Value> = Vec::new();

        if let Some(folder_id) = folder {
            let kind: Option<String> = self
                .conn
                .query_row(
                    "SELECT kind FROM folders WHERE id = ?1",
                    params![folder_id.as_str()],
                    |row| row.get(0),
                )
                .optional()?;
            match kind.as_deref() {
                None => return Ok(Vec::new()),
                Some("starred") => clauses.push("m.is_starred = 1".to_owned()),
                Some(_) => {
                    clauses.push("m.folder_id = ?".to_owned());
                    args.push(Value::Text(folder_id.0.clone()));
                }
            }
        }

        if let Some(tag_id) = tag {
            clauses.push(
                "EXISTS (SELECT 1 FROM message_tags mt \
                 WHERE mt.message_id = m.id AND mt.tag_id = ?)"
                    .to_owned(),
            );
            args.push(Value::Text(tag_id.0.clone()));
        }

        match tab {
            FilterTab::All => {}
            FilterTab::Unread => clauses.push("m.is_read = 0".to_owned()),
            FilterTab::Starred => clauses.push("m.is_starred = 1".to_owned()),
            FilterTab::Attachments => clauses.push("m.has_attachments = 1".to_owned()),
            FilterTab::Signed => clauses.push("m.pgp_kind = 'verified'".to_owned()),
        }

        match fts::classify(search_query) {
            SearchMode::None => {}
            SearchMode::Fts(term) => {
                sql.push_str(" JOIN messages_fts ON messages_fts.message_id = m.id");
                clauses.push("messages_fts MATCH ?".to_owned());
                args.push(Value::Text(fts::match_expression(term)));
            }
            SearchMode::Like(term) => {
                clauses.push(fts::LIKE_CLAUSE.to_owned());
                let pattern = fts::like_pattern(term);
                for _ in 0..fts::LIKE_PARAM_COUNT {
                    args.push(Value::Text(pattern.clone()));
                }
            }
        }

        if !clauses.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&clauses.join(" AND "));
        }
        sql.push_str(" ORDER BY m.sent_at_epoch DESC, m.id ASC");

        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(rusqlite::params_from_iter(args.iter()))?;
        let mut messages = Vec::new();
        while let Some(row) = rows.next()? {
            messages.push(row_to_summary(row)?);
        }
        Ok(messages)
    }

    /// Map each duplicate candidate to the next older copy in the same account and folder.
    ///
    /// Compare the complete stored bodies, not snippets alone. Attachments are excluded:
    /// the store has their metadata but cannot establish that their contents are equal.
    pub fn adjacent_duplicate_candidates(&self) -> Result<HashMap<MessageId, MessageId>, StoreError> {
        let mut stmt = self.conn.prepare(
            "WITH ordered AS (
                 SELECT id, LEAD(id) OVER (
                     PARTITION BY account_id, folder_id ORDER BY sent_at_epoch DESC, id
                 ) AS next_id
                 FROM messages
             )
             SELECT newer.id, older.id
             FROM ordered
             JOIN messages newer ON newer.id = ordered.id
             JOIN messages older ON older.id = ordered.next_id
             WHERE newer.has_attachments = 0 AND older.has_attachments = 0
               AND newer.subject = older.subject
               AND newer.from_address = older.from_address
               AND newer.from_name IS older.from_name
               AND newer.to_json = older.to_json AND newer.cc_json = older.cc_json
               AND newer.pgp_kind = older.pgp_kind AND newer.pgp_key_id IS older.pgp_key_id
               AND (newer.body_text != '' OR COALESCE(newer.body_html, '') != '')
               AND newer.snippet = older.snippet
               AND newer.body_text = older.body_text AND newer.body_html IS older.body_html
               AND newer.blocked_remote_images = older.blocked_remote_images
               AND newer.quoted_history_count = older.quoted_history_count
               AND newer.quoted_preview IS older.quoted_preview",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((MessageId::new(row.get::<_, String>(0)?), MessageId::new(row.get::<_, String>(1)?)))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Load a full message payload, including body, headers, tags, and attachments.
    pub fn get_message(&self, id: &MessageId) -> Result<Option<MessageDetail>, StoreError> {
        let sql = format!(
            "SELECT {MESSAGE_COLUMNS}, m.body_text, m.body_html, m.headers_json, \
             m.blocked_remote_images, m.quoted_history_count, m.quoted_preview \
             FROM messages m WHERE m.id = ?1"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![id.as_str()])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };

        let summary = row_to_summary(row)?;
        let body_text: String = row.get(20)?;
        let body_html: Option<String> = row.get(21)?;
        let headers_json: String = row.get(22)?;
        let headers: Vec<(String, String)> = serde_json::from_str(&headers_json)?;
        let blocked_remote_images = to_u32(row.get::<_, i64>(23)?);
        let quoted_history_count = to_u32(row.get::<_, i64>(24)?);
        let quoted_preview: Option<String> = row.get(25)?;
        drop(rows);
        drop(stmt);

        let mut att_stmt = self.conn.prepare(
            "SELECT id, filename, mime_type, size_bytes FROM attachments \
             WHERE message_id = ?1 ORDER BY rowid ASC",
        )?;
        let mut att_rows = att_stmt.query(params![id.as_str()])?;
        let mut attachments = Vec::new();
        while let Some(att_row) = att_rows.next()? {
            attachments.push(AttachmentMeta {
                id: att_row.get(0)?,
                filename: att_row.get(1)?,
                mime_type: att_row.get(2)?,
                size_bytes: to_u64(att_row.get(3)?),
            });
        }

        Ok(Some(MessageDetail {
            summary,
            body_text,
            body_html,
            headers,
            attachments,
            blocked_remote_images,
            quoted_history_count,
            quoted_preview,
        }))
    }

    /// Insert or replace a full message and refresh its FTS5 index entry.
    pub fn upsert_message(&self, msg: &MessageDetail) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        upsert_message_conn(&tx, msg)?;
        tx.commit()?;
        Ok(())
    }
}

/// Upsert a message inside an existing connection or transaction.
pub(crate) fn upsert_message_conn(
    conn: &Connection,
    msg: &MessageDetail,
) -> Result<(), StoreError> {
    msg.validate()?;
    let summary = &msg.summary;
    let (pgp_kind, pgp_key_id) = pgp_parts(&summary.pgp);
    let to_json = encode_addresses(&summary.to)?;
    let cc_json = encode_addresses(&summary.cc)?;
    let headers_json = serde_json::to_string(&msg.headers)?;
    let from_text = sender_text(&summary.from);
    let to_text = recipient_text(&summary.to, &summary.cc);

    conn.execute(
        "INSERT INTO messages (
             id, thread_id, account_id, folder_id, from_name, from_address,
             to_json, cc_json, subject, snippet, sent_at_epoch, display_time,
             size_bytes, is_read, is_starred, has_attachments, thread_count,
             pgp_kind, pgp_key_id, body_text, body_html, headers_json,
             blocked_remote_images, quoted_history_count, quoted_preview
         ) VALUES (
             ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
             ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25
         )
         ON CONFLICT(id) DO UPDATE SET
             thread_id = excluded.thread_id,
             account_id = excluded.account_id,
             folder_id = excluded.folder_id,
             from_name = excluded.from_name,
             from_address = excluded.from_address,
             to_json = excluded.to_json,
             cc_json = excluded.cc_json,
             subject = excluded.subject,
             snippet = excluded.snippet,
             sent_at_epoch = excluded.sent_at_epoch,
             display_time = excluded.display_time,
             size_bytes = excluded.size_bytes,
             is_read = COALESCE(messages.local_read, excluded.is_read),
             is_starred = excluded.is_starred,
             has_attachments = excluded.has_attachments,
             thread_count = excluded.thread_count,
             pgp_kind = excluded.pgp_kind,
             pgp_key_id = excluded.pgp_key_id,
             body_text = excluded.body_text,
             body_html = excluded.body_html,
             headers_json = excluded.headers_json,
             blocked_remote_images = excluded.blocked_remote_images,
             quoted_history_count = excluded.quoted_history_count,
             quoted_preview = excluded.quoted_preview",
        params![
            summary.id.as_str(),
            summary.thread_id.as_str(),
            summary.account_id.as_str(),
            summary.folder_id.as_str(),
            summary.from.name,
            summary.from.address,
            to_json,
            cc_json,
            summary.subject,
            summary.snippet,
            summary.sent_at_epoch,
            summary.display_time,
            to_i64(summary.size_bytes),
            i64::from(summary.is_read),
            i64::from(summary.is_starred),
            i64::from(summary.has_attachments),
            i64::from(summary.thread_count),
            pgp_kind,
            pgp_key_id,
            msg.body_text,
            msg.body_html,
            headers_json,
            i64::from(msg.blocked_remote_images),
            i64::from(msg.quoted_history_count),
            msg.quoted_preview,
        ],
    )?;

    conn.execute(
        "DELETE FROM attachments WHERE message_id = ?1",
        params![summary.id.as_str()],
    )?;
    for attachment in &msg.attachments {
        conn.execute(
            "INSERT INTO attachments (id, message_id, filename, mime_type, size_bytes) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                attachment.id,
                summary.id.as_str(),
                attachment.filename,
                attachment.mime_type,
                to_i64(attachment.size_bytes),
            ],
        )?;
    }

    conn.execute(
        "DELETE FROM message_tags WHERE message_id = ?1",
        params![summary.id.as_str()],
    )?;
    for (index, tag) in summary.tags.iter().enumerate() {
        let position = i64::try_from(index).unwrap_or(i64::MAX);
        conn.execute(
            "INSERT OR IGNORE INTO message_tags (message_id, tag_id, position) \
             VALUES (?1, ?2, ?3)",
            params![summary.id.as_str(), tag.as_str(), position],
        )?;
    }

    conn.execute(
        "DELETE FROM messages_fts WHERE message_id = ?1",
        params![summary.id.as_str()],
    )?;
    conn.execute(
        "INSERT INTO messages_fts (message_id, subject, snippet, body, from_text, to_text) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            summary.id.as_str(),
            summary.subject,
            summary.snippet,
            msg.body_text,
            from_text,
            to_text,
        ],
    )?;
    Ok(())
}

