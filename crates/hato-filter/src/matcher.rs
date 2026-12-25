//! Pure rule matching over an in-memory [`MessageDetail`].

use hato_domain::{
    ConditionField, EmailAddress, FilterCondition, FilterRule, MatchMode, MessageDetail,
};

/// Returns `true` when `msg` satisfies `rule`'s conditions.
///
/// The mode is taken from [`FilterRule::match_mode`]:
/// - [`MatchMode::All`]: every condition must match (vacuously true for none).
/// - [`MatchMode::Any`]: at least one condition must match.
///
/// Enabled flags, account scope, and action side effects are intentionally
/// handled by the executor so this predicate stays reusable and side-effect
/// free.
pub fn matches_rule(rule: &FilterRule, msg: &MessageDetail) -> bool {
    match rule.match_mode {
        MatchMode::All => rule.conditions.iter().all(|c| matches_condition(c, msg)),
        MatchMode::Any => rule.conditions.iter().any(|c| matches_condition(c, msg)),
    }
}

/// Evaluates one condition against the message field it names.
pub fn matches_condition(condition: &FilterCondition, msg: &MessageDetail) -> bool {
    match condition.field {
        ConditionField::From => any_from(msg, |candidate| condition.matches(candidate)),
        ConditionField::To => any_recipient(msg, |candidate| condition.matches(candidate)),
        ConditionField::Subject => condition.matches(&msg.summary.subject),
        ConditionField::HeaderListId => any_list_id(msg, |candidate| condition.matches(candidate)),
        ConditionField::Body => any_body(msg, |candidate| condition.matches(candidate)),
        ConditionField::HasAttachment => {
            let truthy = msg.summary.has_attachments || !msg.attachments.is_empty();
            condition.matches(if truthy { "true" } else { "false" })
        }
    }
}

fn any_address(address: &EmailAddress, predicate: &impl Fn(&str) -> bool) -> bool {
    if predicate(&address.address) {
        return true;
    }
    if let Some(name) = address.name.as_deref()
        && predicate(name)
    {
        return true;
    }
    predicate(&address.to_string())
}

fn any_from(msg: &MessageDetail, predicate: impl Fn(&str) -> bool) -> bool {
    any_address(&msg.summary.from, &predicate)
        || msg
            .headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("From"))
            .any(|(_, value)| predicate(value))
}

fn any_recipient(msg: &MessageDetail, predicate: impl Fn(&str) -> bool) -> bool {
    msg.summary
        .to
        .iter()
        .chain(&msg.summary.cc)
        .any(|address| any_address(address, &predicate))
}

fn any_body(msg: &MessageDetail, predicate: impl Fn(&str) -> bool) -> bool {
    if predicate(msg.reader_text()) {
        return true;
    }
    match msg.body_html.as_deref() {
        Some(html) => predicate(html),
        None => false,
    }
}

/// Matches the `List-Id` header, accepting the full value (`list.lists.host`),
/// the angle-bracket payload, or the leading identifier (`list`) used by
/// [`ConditionField::HeaderListId`] rules.
fn any_list_id(msg: &MessageDetail, predicate: impl Fn(&str) -> bool) -> bool {
    let Some(raw) = msg.header("List-Id") else {
        return false;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    if predicate(trimmed) {
        return true;
    }
    let inner = match (trimmed.find('<'), trimmed.rfind('>')) {
        (Some(start), Some(end)) if start < end => trimmed[start + 1..end].trim(),
        _ => trimmed,
    };
    if inner != trimmed && predicate(inner) {
        return true;
    }
    if let Some((first, _)) = inner.split_once('.')
        && predicate(first)
    {
        return true;
    }
    false
}

