#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::{AccountId, DomainError, FolderId, RuleId, TagId};

/// How multiple conditions inside a rule combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchMode {
    #[default]
    All,
    Any,
}

/// Message part inspected by a filter condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionField { From, To, Subject, HeaderListId, Body, HasAttachment }

impl ConditionField {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::From => "from",
            Self::To => "to",
            Self::Subject => "subject",
            Self::HeaderListId => "header_list_id",
            Self::Body => "body",
            Self::HasAttachment => "has_attachment",
        }
    }
}

/// Comparison operator applied to a condition value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionOp { Contains, Equals, StartsWith, EndsWith, IsTrue }

impl ConditionOp {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Contains => "contains",
            Self::Equals => "equals",
            Self::StartsWith => "starts_with",
            Self::EndsWith => "ends_with",
            Self::IsTrue => "is_true",
        }
    }
}

/// One predicate inside a filter rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterCondition { pub field: ConditionField, pub op: ConditionOp, pub value: String }

impl FilterCondition {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.op == ConditionOp::IsTrue {
            if self.field != ConditionField::HasAttachment {
                return Err(DomainError::InvalidFilterCondition(format!(
                    "is_true requires has_attachment, got {}",
                    self.field.as_str()
                )));
            }
        } else if self.value.trim().is_empty() {
            return Err(DomainError::InvalidFilterCondition(format!(
                "{} requires a non-empty value",
                self.op.as_str()
            )));
        }
        Ok(())
    }

    /// Case-insensitive match against one candidate string. `IsTrue` parses truthy tokens.
    pub fn matches(&self, candidate: &str) -> bool {
        if self.op == ConditionOp::IsTrue {
            let normalized = candidate.trim().to_ascii_lowercase();
            return matches!(normalized.as_str(), "true" | "1" | "yes" | "on");
        }
        let haystack = candidate.trim().to_lowercase();
        let needle = self.value.trim().to_lowercase();
        match self.op {
            ConditionOp::Contains => haystack.contains(needle.as_str()),
            ConditionOp::Equals => haystack == needle,
            ConditionOp::StartsWith => haystack.starts_with(needle.as_str()),
            ConditionOp::EndsWith => haystack.ends_with(needle.as_str()),
            ConditionOp::IsTrue => false,
        }
    }
}

/// Side effect performed when a rule matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterAction { AddTag(TagId), MoveToFolder(FolderId), MarkRead, Star, StopProcessing }

impl FilterAction {
    pub fn validate(&self) -> Result<(), DomainError> {
        match self {
            Self::AddTag(tag_id) if tag_id.is_blank() => Err(DomainError::InvalidFilterRule(
                "AddTag requires a non-empty tag id".to_owned(),
            )),
            Self::MoveToFolder(folder_id) if folder_id.is_blank() => {
                Err(DomainError::InvalidFilterRule(
                    "MoveToFolder requires a non-empty folder id".to_owned(),
                ))
            }
            _ => Ok(()),
        }
    }

    pub const fn stops_processing(&self) -> bool {
        matches!(self, Self::StopProcessing)
    }
}

/// A local filter rule configured in the settings center.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterRule {
    pub id: RuleId, pub name: String, pub enabled: bool, pub account_scope: Option<AccountId>,
    pub match_mode: MatchMode, pub conditions: Vec<FilterCondition>,
    pub actions: Vec<FilterAction>, pub apply_on_receive: bool, pub apply_on_sent: bool,
    pub hit_count: u32,
}

impl FilterRule {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.id.is_blank() {
            return Err(DomainError::InvalidFilterRule("rule id must not be empty".to_owned()));
        }
        if self.name.trim().is_empty() {
            return Err(DomainError::InvalidFilterRule("rule name must not be empty".to_owned()));
        }
        if self.conditions.is_empty() {
            return Err(DomainError::InvalidFilterRule(
                "rule must have at least one condition".to_owned(),
            ));
        }
        if self.actions.is_empty() {
            return Err(DomainError::InvalidFilterRule(
                "rule must have at least one action".to_owned(),
            ));
        }
        if self.account_scope.as_ref().is_some_and(AccountId::is_blank) {
            return Err(DomainError::InvalidFilterRule(
                "account_scope must not be blank".to_owned(),
            ));
        }
        for condition in &self.conditions {
            condition
                .validate()
                .map_err(|err| DomainError::InvalidFilterRule(err.to_string()))?;
        }
        for action in &self.actions {
            action.validate()?;
        }
        Ok(())
    }

    /// Whether the rule applies to the given account (global rules always do).
    pub fn applies_to_account(&self, account_id: &AccountId) -> bool {
        self.account_scope.as_ref().is_none_or(|scope| scope == account_id)
    }

    /// Enabled, in scope, and triggered for a received or sent message.
    pub fn is_applicable(&self, account_id: &AccountId, received: bool) -> bool {
        let direction_ok = if received { self.apply_on_receive } else { self.apply_on_sent };
        self.enabled && self.applies_to_account(account_id) && direction_ok
    }

    pub fn stops_processing(&self) -> bool {
        self.actions.iter().any(FilterAction::stops_processing)
    }
}

