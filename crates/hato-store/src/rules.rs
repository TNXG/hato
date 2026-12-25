use hato_domain::{FilterRule, MatchMode, RuleId};
use rusqlite::{params, Connection, Row};

use crate::convert::to_u32;
use crate::{MailStore, StoreError};

fn match_mode_str(mode: MatchMode) -> &'static str {
    match mode {
        MatchMode::All => "all",
        MatchMode::Any => "any",
    }
}

fn parse_match_mode(raw: &str) -> Result<MatchMode, StoreError> {
    match raw {
        "all" => Ok(MatchMode::All),
        "any" => Ok(MatchMode::Any),
        other => Err(StoreError::CorruptData(format!(
            "unknown match mode '{other}'"
        ))),
    }
}

fn row_to_rule(row: &Row<'_>) -> Result<FilterRule, StoreError> {
    let match_raw: String = row.get(4)?;
    let conditions_json: String = row.get(5)?;
    let actions_json: String = row.get(6)?;
    Ok(FilterRule {
        id: row.get::<_, String>(0)?.into(),
        name: row.get(1)?,
        enabled: row.get::<_, i64>(2)? != 0,
        account_scope: row.get::<_, Option<String>>(3)?.map(Into::into),
        match_mode: parse_match_mode(&match_raw)?,
        conditions: serde_json::from_str(&conditions_json)?,
        actions: serde_json::from_str(&actions_json)?,
        apply_on_receive: row.get::<_, i64>(7)? != 0,
        apply_on_sent: row.get::<_, i64>(8)? != 0,
        hit_count: to_u32(row.get::<_, i64>(9)?),
    })
}

/// Insert or replace a filter rule inside an existing connection or transaction.
pub(crate) fn upsert_rule_conn(conn: &Connection, rule: &FilterRule) -> Result<(), StoreError> {
    rule.validate()?;
    let conditions_json = serde_json::to_string(&rule.conditions)?;
    let actions_json = serde_json::to_string(&rule.actions)?;
    let account_scope = rule.account_scope.as_ref().map(|id| id.as_str());
    conn.execute(
        "INSERT INTO rules (
             id, name, enabled, account_scope, match_mode, conditions_json,
             actions_json, apply_on_receive, apply_on_sent, hit_count
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(id) DO UPDATE SET
             name = excluded.name,
             enabled = excluded.enabled,
             account_scope = excluded.account_scope,
             match_mode = excluded.match_mode,
             conditions_json = excluded.conditions_json,
             actions_json = excluded.actions_json,
             apply_on_receive = excluded.apply_on_receive,
             apply_on_sent = excluded.apply_on_sent,
             hit_count = excluded.hit_count",
        params![
            rule.id.as_str(),
            rule.name,
            i64::from(rule.enabled),
            account_scope,
            match_mode_str(rule.match_mode),
            conditions_json,
            actions_json,
            i64::from(rule.apply_on_receive),
            i64::from(rule.apply_on_sent),
            i64::from(rule.hit_count),
        ],
    )?;
    Ok(())
}

impl MailStore {
    /// List filter rules in insertion order.
    pub fn list_rules(&self) -> Result<Vec<FilterRule>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, enabled, account_scope, match_mode, conditions_json, \
                    actions_json, apply_on_receive, apply_on_sent, hit_count \
             FROM rules ORDER BY rowid ASC",
        )?;
        let mut rows = stmt.query([])?;
        let mut rules = Vec::new();
        while let Some(row) = rows.next()? {
            rules.push(row_to_rule(row)?);
        }
        Ok(rules)
    }

    /// Insert or replace a filter rule.
    pub fn upsert_rule(&self, rule: &FilterRule) -> Result<(), StoreError> {
        upsert_rule_conn(&self.conn, rule)
    }

    /// Delete a rule by id. Deleting an unknown id succeeds without error.
    pub fn delete_rule(&self, id: &RuleId) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM rules WHERE id = ?1", params![id.as_str()])?;
        Ok(())
    }

    /// Increment a rule's hit counter, returning an error for unknown rules.
    pub fn increment_rule_hit(&self, id: &RuleId) -> Result<(), StoreError> {
        let changed = self.conn.execute(
            "UPDATE rules SET hit_count = hit_count + 1 WHERE id = ?1",
            params![id.as_str()],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound(format!("rule {}", id)));
        }
        Ok(())
    }
}
