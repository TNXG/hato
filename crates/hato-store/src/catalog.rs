use hato_domain::{Account, AccountId, AppSettings, Folder, Tag};
use rusqlite::{params, OptionalExtension};

use crate::convert::{parse_folder_kind, parse_protocol, to_u32};
use crate::{MailStore, StoreError};

const SETTINGS_KEY: &str = "app_settings";

impl MailStore {
    /// List configured mail accounts in insertion order.
    pub fn list_accounts(&self) -> Result<Vec<Account>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, display_name, email, protocol, signature, server_config_json \
             FROM accounts ORDER BY rowid ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut accounts = Vec::new();
        while let Some(row) = rows.next()? {
            let protocol_raw: String = row.get(3)?;
            let server_json: Option<String> = row.get(5)?;
            let server = match server_json {
                Some(json) if !json.trim().is_empty() => Some(serde_json::from_str(&json)?),
                _ => None,
            };
            accounts.push(Account {
                id: row.get::<_, String>(0)?.into(),
                display_name: row.get(1)?,
                email: row.get(2)?,
                protocol: parse_protocol(&protocol_raw)?,
                signature: row.get(4)?,
                server,
            });
        }
        Ok(accounts)
    }

    /// List folders in sidebar order with live unread counts.
    ///
    /// The starred folder reports unread starred messages across all folders.
    pub fn list_folders(&self) -> Result<Vec<Folder>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT f.id, f.account_id, f.name, f.kind,
                    CASE WHEN f.kind = 'starred' THEN
                        (SELECT COUNT(*) FROM messages m
                         WHERE m.is_starred = 1 AND m.is_read = 0)
                    ELSE
                        (SELECT COUNT(*) FROM messages m
                         WHERE m.folder_id = f.id AND m.is_read = 0)
                    END AS unread
             FROM folders f
             ORDER BY f.sort_order ASC, f.id ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut folders = Vec::new();
        while let Some(row) = rows.next()? {
            let kind_raw: String = row.get(3)?;
            let account_id: Option<String> = row.get(1)?;
            folders.push(Folder {
                id: row.get::<_, String>(0)?.into(),
                account_id: account_id.map(AccountId::from),
                name: row.get(2)?,
                kind: parse_folder_kind(&kind_raw)?,
                unread_count: to_u32(row.get::<_, i64>(4)?),
            });
        }
        Ok(folders)
    }

    /// Insert or replace a tag after validating its colour and name.
    pub fn upsert_tag(&self, tag: &Tag) -> Result<(), StoreError> {
        tag.validate()?;
        self.conn.execute(
            "INSERT INTO tags (id, name, color_hex) VALUES (?1, ?2, ?3) \
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, \
             color_hex = excluded.color_hex",
            params![tag.id.as_str(), tag.name, tag.color_hex],
        )?;
        Ok(())
    }

    /// List tags in insertion order.
    pub fn list_tags(&self) -> Result<Vec<Tag>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color_hex FROM tags ORDER BY rowid ASC")?;
        let mut rows = stmt.query([])?;
        let mut tags = Vec::new();
        while let Some(row) = rows.next()? {
            tags.push(Tag {
                id: row.get::<_, String>(0)?.into(),
                name: row.get(1)?,
                color_hex: row.get(2)?,
            });
        }
        Ok(tags)
    }

    /// Load persisted settings, falling back to [`AppSettings::default`].
    pub fn load_settings(&self) -> Result<AppSettings, StoreError> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![SETTINGS_KEY],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json)?),
            None => Ok(AppSettings::default()),
        }
    }

    /// Validate and persist application settings.
    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), StoreError> {
        settings.validate()?;
        let json = serde_json::to_string(settings)?;
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![SETTINGS_KEY, json],
        )?;
        Ok(())
    }
}
