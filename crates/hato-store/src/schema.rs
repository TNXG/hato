use rusqlite::Connection;

use crate::StoreError;

const MIGRATION_V1: &str = r#"
CREATE TABLE accounts (
    id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    email TEXT NOT NULL,
    protocol TEXT NOT NULL,
    signature TEXT NOT NULL DEFAULT ''
);

CREATE TABLE folders (
    id TEXT PRIMARY KEY,
    account_id TEXT REFERENCES accounts(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE tags (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    color_hex TEXT NOT NULL
);

CREATE TABLE messages (
    id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    folder_id TEXT NOT NULL,
    from_name TEXT,
    from_address TEXT NOT NULL,
    to_json TEXT NOT NULL,
    cc_json TEXT NOT NULL,
    subject TEXT NOT NULL,
    snippet TEXT NOT NULL,
    sent_at_epoch INTEGER NOT NULL,
    display_time TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    is_read INTEGER NOT NULL DEFAULT 0,
    is_starred INTEGER NOT NULL DEFAULT 0,
    has_attachments INTEGER NOT NULL DEFAULT 0,
    thread_count INTEGER NOT NULL DEFAULT 1,
    pgp_kind TEXT NOT NULL DEFAULT 'none',
    pgp_key_id TEXT,
    body_text TEXT NOT NULL DEFAULT '',
    body_html TEXT,
    headers_json TEXT NOT NULL DEFAULT '[]',
    blocked_remote_images INTEGER NOT NULL DEFAULT 0,
    quoted_history_count INTEGER NOT NULL DEFAULT 0,
    quoted_preview TEXT
);

CREATE INDEX idx_messages_folder ON messages(folder_id, sent_at_epoch DESC);
CREATE INDEX idx_messages_sent ON messages(sent_at_epoch DESC);

CREATE TABLE message_tags (
    message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (message_id, tag_id)
);

CREATE INDEX idx_message_tags_tag ON message_tags(tag_id);

CREATE TABLE attachments (
    id TEXT NOT NULL,
    message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    filename TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    PRIMARY KEY (message_id, id)
);

CREATE TABLE rules (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    account_scope TEXT,
    match_mode TEXT NOT NULL DEFAULT 'all',
    conditions_json TEXT NOT NULL,
    actions_json TEXT NOT NULL,
    apply_on_receive INTEGER NOT NULL DEFAULT 0,
    apply_on_sent INTEGER NOT NULL DEFAULT 0,
    hit_count INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE drafts (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    in_reply_to TEXT,
    to_json TEXT NOT NULL,
    cc_json TEXT NOT NULL,
    bcc_json TEXT NOT NULL,
    subject TEXT NOT NULL,
    body_markdown TEXT NOT NULL,
    quoted_original TEXT,
    pgp_encrypt INTEGER NOT NULL DEFAULT 0,
    pgp_sign INTEGER NOT NULL DEFAULT 0,
    attachments_json TEXT NOT NULL
);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE VIRTUAL TABLE messages_fts USING fts5(
    message_id UNINDEXED,
    subject,
    snippet,
    body,
    from_text,
    to_text,
    tokenize = 'trigram'
);
"#;

const MIGRATION_V2: &str = r#"
ALTER TABLE accounts ADD COLUMN server_config_json TEXT;

CREATE TABLE sync_cursors (
    account_id TEXT NOT NULL,
    folder_name TEXT NOT NULL,
    uid_validity INTEGER NOT NULL,
    last_uid INTEGER NOT NULL,
    highest_modseq INTEGER NOT NULL,
    PRIMARY KEY (account_id, folder_name)
);
"#;

const MIGRATION_V3: &str = r#"
ALTER TABLE messages ADD COLUMN local_read INTEGER;

CREATE INDEX idx_messages_account_folder_order
    ON messages(account_id, folder_id, sent_at_epoch DESC, id);
"#;

const MIGRATION_V4: &str = r#"
CREATE TABLE pending_read_changes (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    message_id TEXT NOT NULL UNIQUE REFERENCES messages(id) ON DELETE CASCADE,
    is_read INTEGER NOT NULL
);
"#;

const MIGRATIONS: &[&str] = &[MIGRATION_V1, MIGRATION_V2, MIGRATION_V3, MIGRATION_V4];

/// Apply connection-local pragmas: WAL journaling, foreign keys, busy timeout.
pub(crate) fn configure(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )?;
    Ok(())
}

/// Advance the database schema to the latest migration using `PRAGMA user_version`.
pub(crate) fn migrate(conn: &mut Connection) -> Result<(), StoreError> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let applied = usize::try_from(version).unwrap_or(0);
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        let next = i64::try_from(index + 1).unwrap_or(i64::MAX);
        tx.pragma_update(None, "user_version", next)?;
        tx.commit()?;
    }
    Ok(())
}
