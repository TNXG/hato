//! Transitions that keep real `TextEdit` buffers, route drafts, and rule editor inputs in sync.

use hato_domain::{
    AccountId, Draft, EmailAddress, FilterRule, RuleId,
};
use crate::model::effects::UiEffect;
use crate::model::onboarding::set_edit_text;
use crate::model::state::{AppState, Route};

impl AppState {
    /// Mirror the search `TextEdit` into the filterable search query.
    pub fn sync_search_from_input(&mut self) {
        self.search_query = self.search_input.text.clone();
        self.swiped_row = None;
    }

    /// Mirror the composer's real text buffers into the active `Route::Compose` draft.
    pub fn sync_compose_from_inputs(&mut self) {
        let to = parse_recipients(&self.compose_to.text);
        let cc = parse_recipients(&self.compose_cc.text);
        let subject = self.compose_subject.text.clone();
        let body = self.compose_body.text.clone();
        if let Route::Compose(draft) = &mut self.active_route {
            draft.to = to;
            draft.cc = cc;
            draft.subject = subject;
            draft.body_markdown = body;
        }
    }

    pub(crate) fn load_compose_inputs(&mut self, draft: &Draft) {
        let to = draft.to.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
        let cc = draft.cc.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
        set_edit_text(&mut self.compose_to, to);
        set_edit_text(&mut self.compose_cc, cc);
        set_edit_text(&mut self.compose_subject, draft.subject.clone());
        set_edit_text(&mut self.compose_body, draft.body_markdown.clone());
    }

    /// The active composer draft, if a compose route is open.
    pub fn compose_draft(&self) -> Option<&Draft> {
        match &self.active_route {
            Route::Compose(draft) => Some(draft),
            _ => None,
        }
    }

    pub fn toggle_compose_pgp_encrypt(&mut self) {
        self.sync_compose_from_inputs();
        if let Route::Compose(draft) = &mut self.active_route {
            draft.pgp_encrypt = !draft.pgp_encrypt;
        }
    }

    pub fn toggle_compose_pgp_sign(&mut self) {
        self.sync_compose_from_inputs();
        if let Route::Compose(draft) = &mut self.active_route {
            draft.pgp_sign = !draft.pgp_sign;
        }
    }

    /// Select a filter rule and load its name/value into the real editor buffers.
    pub fn select_rule(&mut self, rule_id: impl Into<RuleId>) {
        self.selected_rule_id = Some(rule_id.into());
        self.prepare_rule_inputs();
    }

    /// Load the selected (or first) rule into the editor `TextEdit` buffers.
    pub fn prepare_rule_inputs(&mut self) {
        let Some(rule) = self.rule_for_editor() else {
            return;
        };
        let name = rule.name.clone();
        let value = rule.conditions.first().map(|c| c.value.clone()).unwrap_or_default();
        set_edit_text(&mut self.rule_name_input, name);
        set_edit_text(&mut self.rule_value_input, value);
    }

    pub fn sync_rule_name_from_input(&mut self) {
        let name = self.rule_name_input.text.clone();
        let selected = self.selected_rule_id.clone();
        if let Some(rule) = self.rule_for_editor_mut(selected.as_ref()) {
            rule.name = name;
        }
    }

    pub fn sync_rule_value_from_input(&mut self) {
        let value = self.rule_value_input.text.clone();
        let selected = self.selected_rule_id.clone();
        if let Some(rule) = self.rule_for_editor_mut(selected.as_ref())
            && let Some(condition) = rule.conditions.first_mut()
        {
            condition.value = value;
        }
    }

    fn rule_for_editor(&self) -> Option<&FilterRule> {
        let id = self.selected_rule_id.as_ref();
        id.and_then(|id| self.rules.iter().find(|rule| &rule.id == id))
            .or_else(|| self.rules.first())
    }

    fn rule_for_editor_mut(&mut self, selected: Option<&RuleId>) -> Option<&mut FilterRule> {
        if let Some(id) = selected
            && let Some(index) = self.rules.iter().position(|rule| &rule.id == id)
        {
            return self.rules.get_mut(index);
        }
        self.rules.first_mut()
    }

    /// Toggle a rule's enabled flag, queueing a [`UiEffect::SaveRule`] for the updated rule.
    pub fn toggle_rule_enabled(&mut self, rule_id: &RuleId) -> Option<bool> {
        let (enabled, updated) = {
            let rule = self.rules.iter_mut().find(|rule| &rule.id == rule_id)?;
            rule.enabled = !rule.enabled;
            (rule.enabled, rule.clone())
        };
        self.pending_effects.push(UiEffect::SaveRule(updated));
        Some(enabled)
    }

    pub fn is_account_collapsed(&self, account_id: &AccountId) -> bool {
        self.collapsed_accounts.contains(account_id)
    }

    pub fn toggle_account_collapsed(&mut self, account_id: impl Into<AccountId>) {
        let account_id = account_id.into();
        if let Some(index) = self.collapsed_accounts.iter().position(|id| id == &account_id) {
            self.collapsed_accounts.remove(index);
        } else {
            self.collapsed_accounts.push(account_id);
        }
    }

    /// Open the dedicated quoted-original reply tab for the selected message.
    pub fn open_reply_for_selected(&mut self, reply_all: bool, quoted_body: String) {
        let Some(detail) = self.selected_message.as_ref() else {
            self.status_notice = Some("请先选择一封邮件".to_owned());
            return;
        };
        let summary = &detail.summary;
        let account_email = self
            .accounts
            .iter()
            .find(|a| a.id == summary.account_id)
            .map(|a| a.email.clone());
        let is_self = |addr: &EmailAddress| {
            account_email
                .as_deref()
                .is_some_and(|email| email.eq_ignore_ascii_case(&addr.address))
        };
        let mut to = vec![summary.from.clone()];
        let mut cc = Vec::new();
        if reply_all {
            let add = |list: &mut Vec<EmailAddress>, addr: &EmailAddress| {
                let duplicate = list
                    .iter()
                    .any(|e| e.address.eq_ignore_ascii_case(&addr.address));
                if !is_self(addr) && !duplicate {
                    list.push(addr.clone());
                }
            };
            for addr in &summary.to {
                add(&mut to, addr);
            }
            for addr in &summary.cc {
                add(&mut cc, addr);
            }
        }
        let draft = Draft {
            id: format!("draft-{}", summary.id),
            account_id: summary.account_id.clone(),
            in_reply_to: Some(summary.id.clone()),
            to,
            cc,
            bcc: Vec::new(),
            subject: reply_subject(&summary.subject),
            body_markdown: String::new(),
            quoted_original: (!quoted_body.trim().is_empty()).then_some(quoted_body),
            pgp_encrypt: summary.pgp.is_encrypted(),
            pgp_sign: false,
            attachments: Vec::new(),
        };
        self.status_notice = None;
        self.open_compose(draft);
    }
}

fn parse_recipients(text: &str) -> Vec<EmailAddress> {
    text.split([',', ';', '\n'])
        .filter_map(|part| {
            let part = part.trim();
            if part.is_empty() {
                return None;
            }
            if let Some((name, rest)) = part.split_once('<') {
                let address = rest.trim_end_matches('>').trim();
                if address.is_empty() {
                    return None;
                }
                let name = name.trim().trim_matches('"');
                Some(EmailAddress::new((!name.is_empty()).then_some(name), address))
            } else {
                Some(EmailAddress::new(None, part))
            }
        })
        .collect()
}

fn reply_subject(subject: &str) -> String {
    let trimmed = subject.trim_start();
    if trimmed
        .get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("re:"))
    {
        subject.to_owned()
    } else {
        format!("Re: {subject}")
    }
}
