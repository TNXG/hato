#![forbid(unsafe_code)]
//! Local email filter rule evaluation and batch execution.
//!
//! The crate is split into a pure matcher ([`matches_rule`]) and a store-backed
//! executor ([`evaluate_rules`], [`apply_rules_to_message`],
//! [`run_rules_on_folder`]). Matching never touches the database; only the
//! `apply_*` / `run_*` entry points perform mutations through
//! [`hato_store::MailStore`].

mod matcher;

use hato_domain::{FilterRule, FolderId, MessageDetail, MessageId, RuleId, TagId};
use hato_store::{MailStore, StoreError};
use thiserror::Error;

pub use matcher::matches_rule;

/// Errors surfaced while evaluating or applying filter rules.
#[derive(Debug, Error)]
pub enum FilterError {
    /// A store query or mutation failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// A message was listed for batch processing but disappeared before it
    /// could be loaded.
    #[error("message {0} was listed but not found in the store")]
    MissingMessage(MessageId),
}

/// Combined effect of every rule that matched one message.
///
/// `moved_to` holds the final destination when multiple matching rules move
/// the message; `added_tags` is de-duplicated while preserving action order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RuleEvalOutcome {
    pub matched_rules: Vec<RuleId>,
    pub added_tags: Vec<TagId>,
    pub moved_to: Option<FolderId>,
    pub marked_read: bool,
    pub starred: bool,
}

/// Summary of a batch run over a folder (or every message when unfiltered).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatchApplyReport {
    pub scanned: usize,
    pub matched_messages: usize,
    pub rule_hits: usize,
}

impl RuleEvalOutcome {
    /// `true` when at least one rule matched the message.
    pub fn is_match(&self) -> bool {
        !self.matched_rules.is_empty()
    }
}

/// Evaluates all rules against a message without mutating any store.
///
/// Rules are consulted in order. Disabled rules and rules scoped to another
/// account are skipped. A matching rule's actions are folded into the outcome
/// (tags de-duplicated, last move wins, flags latched to `true`), and
/// [`hato_domain::FilterAction::StopProcessing`] halts evaluation after that
/// rule's remaining actions have been recorded.
pub fn evaluate_rules(rules: &[FilterRule], msg: &MessageDetail) -> RuleEvalOutcome {
    let mut outcome = RuleEvalOutcome::default();
    for rule in rules {
        if !rule.enabled || !rule.applies_to_account(&msg.summary.account_id) {
            continue;
        }
        if !matches_rule(rule, msg) {
            continue;
        }
        outcome.matched_rules.push(rule.id.clone());
        let mut stop = false;
        for action in &rule.actions {
            use hato_domain::FilterAction;
            match action {
                FilterAction::AddTag(tag) => {
                    if !outcome.added_tags.contains(tag) {
                        outcome.added_tags.push(tag.clone());
                    }
                }
                FilterAction::MoveToFolder(folder) => {
                    outcome.moved_to = Some(folder.clone());
                }
                FilterAction::MarkRead => outcome.marked_read = true,
                FilterAction::Star => outcome.starred = true,
                FilterAction::StopProcessing => stop = true,
            }
        }
        if stop {
            break;
        }
    }
    outcome
}

/// Evaluates the rules for `msg` and persists their actions through `store`.
///
/// Message flags, tags, folder moves, and rule hit counters are all updated.
/// Hit counters are only bumped for rules that are persisted in the store;
/// ad-hoc rules that were never upserted are still evaluated and applied.
pub fn apply_rules_to_message(
    store: &MailStore,
    rules: &[FilterRule],
    msg: &MessageDetail,
) -> Result<RuleEvalOutcome, FilterError> {
    let outcome = evaluate_rules(rules, msg);
    let message_id = &msg.summary.id;

    for tag_id in &outcome.added_tags {
        store.add_tag(message_id, tag_id)?;
    }
    if let Some(folder_id) = &outcome.moved_to {
        store.move_to_folder(message_id, folder_id)?;
    }
    if outcome.marked_read {
        store.set_read(message_id, true)?;
    }
    if outcome.starred {
        store.set_starred(message_id, true)?;
    }
    for rule_id in &outcome.matched_rules {
        match store.increment_rule_hit(rule_id) {
            Ok(()) => {}
            Err(StoreError::NotFound(_)) => {}
            Err(err) => return Err(FilterError::Store(err)),
        }
    }
    Ok(outcome)
}

/// Loads all stored rules and applies them to every message in `folder`.
///
/// `folder == None` scans every message in the store. The message list is
/// snapshotted before mutations, so moving messages out of the folder does not
/// disturb iteration.
pub fn run_rules_on_folder(
    store: &MailStore,
    folder: Option<&FolderId>,
) -> Result<BatchApplyReport, FilterError> {
    let rules = store.list_rules()?;
    let summaries = store.list_messages(
        folder,
        None,
        hato_domain::FilterTab::All,
        "",
    )?;
    let mut report = BatchApplyReport {
        scanned: summaries.len(),
        ..BatchApplyReport::default()
    };
    for summary in &summaries {
        let msg = store
            .get_message(&summary.id)?
            .ok_or_else(|| FilterError::MissingMessage(summary.id.clone()))?;
        let outcome = apply_rules_to_message(store, &rules, &msg)?;
        if outcome.is_match() {
            report.matched_messages += 1;
            report.rule_hits += outcome.matched_rules.len();
        }
    }
    Ok(report)
}
