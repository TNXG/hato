use hato_domain::{
    AccountId, AccountServerConfig, AuthMethod, ConditionField, ConditionOp, Draft, EmailAddress,
    FilterAction, FilterCondition, FilterRule, ImapConfig, MatchMode, MessageId, RuleId, SmtpConfig,
    TlsMode,
};
use hato_ui::{AppState, OnboardingSubmission, UiEffect};

fn draft() -> Draft {
    Draft {
        id: "d-1".to_owned(), account_id: "acc-1".into(), in_reply_to: None,
        to: vec![EmailAddress::new(Some("Aoi"), "aoi@example.org")],
        cc: Vec::new(), bcc: Vec::new(), subject: "Hi".to_owned(),
        body_markdown: "Body".to_owned(), quoted_original: None,
        pgp_encrypt: false, pgp_sign: false, attachments: Vec::new(),
    }
}

fn rule() -> FilterRule {
    FilterRule {
        id: RuleId::new("r-1"), name: "Invoice".to_owned(), enabled: true, account_scope: None,
        match_mode: MatchMode::All,
        conditions: vec![FilterCondition {
            field: ConditionField::Subject, op: ConditionOp::Contains, value: "invoice".to_owned(),
        }],
        actions: vec![FilterAction::Star],
        apply_on_receive: true, apply_on_sent: false, hit_count: 0,
    }
}

fn submission() -> OnboardingSubmission {
    OnboardingSubmission {
        display_name: "Aoi".to_owned(),
        email: "aoi@example.org".to_owned(),
        password: "secret".to_owned(),
        server: AccountServerConfig {
            username: "aoi@example.org".to_owned(),
            imap: ImapConfig {
                host: "imap.example.org".to_owned(),
                port: 993,
                tls: TlsMode::ImplicitTls,
            },
            smtp: SmtpConfig {
                host: "smtp.example.org".to_owned(),
                port: 465,
                tls: TlsMode::ImplicitTls,
            },
            auth: AuthMethod::Password,
        },
        use_oauth2: false,
    }
}

#[test]
fn all_effect_variants_queue_and_drain_in_order() {
    let id = MessageId::new("m-1");
    let account = AccountId::new("acc-1");
    let effects = vec![
        UiEffect::SelectMessage(id.clone()),
        UiEffect::ToggleRead(id.clone()),
        UiEffect::ToggleStar(id.clone()),
        UiEffect::ArchiveMessage(id.clone()),
        UiEffect::DeleteMessage(id.clone()),
        UiEffect::SendDraft(draft()),
        UiEffect::SaveDraft(draft()),
        UiEffect::SaveRule(rule()),
        UiEffect::DeleteRule(RuleId::new("r-1")),
        UiEffect::RunRulesNow,
        UiEffect::SaveSettings,
        UiEffect::RefreshInbox,
        UiEffect::LoginWithPassword(submission()),
        UiEffect::StartOAuth2Login(submission()),
        UiEffect::CancelOAuth2Login,
        UiEffect::RemoveAccount(account.clone()),
        UiEffect::SyncAccount(account),
    ];
    let mut state = AppState::default();
    for effect in &effects {
        state.queue_effect(effect.clone());
    }
    assert_eq!(state.pending_effects, effects);
    let drained = state.drain_effects();
    assert_eq!(drained, effects);
    assert!(state.pending_effects.is_empty());
    assert!(state.drain_effects().is_empty());
    let debug = format!("{:?}", drained[0]);
    assert!(debug.contains("SelectMessage"));
    assert!(format!("{:?}", drained[12]).contains("LoginWithPassword"));
}
