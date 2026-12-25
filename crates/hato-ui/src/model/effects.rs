//! Intents emitted by views and drained by the application controller.

use hato_domain::{AccountId, Draft, FilterRule, MessageId, RuleId};

use crate::model::onboarding::OnboardingSubmission;

/// Side effect requested by a user action in the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEffect {
    /// Open a message in the reading pane.
    SelectMessage(MessageId),
    /// Toggle the read flag of a message.
    ToggleRead(MessageId),
    /// Toggle the star flag of a message.
    ToggleStar(MessageId),
    /// Archive a message into the archive folder.
    ArchiveMessage(MessageId),
    /// Move a message to trash.
    DeleteMessage(MessageId),
    /// Send a draft message.
    SendDraft(Draft),
    /// Persist a draft without sending.
    SaveDraft(Draft),
    /// Create or update a local filter rule.
    SaveRule(FilterRule),
    /// Delete a local filter rule.
    DeleteRule(RuleId),
    /// Run enabled local filter rules against the selected folder.
    RunRulesNow,
    /// Persist current application settings.
    SaveSettings,
    /// Fetch new messages from the configured backend.
    RefreshInbox,
    /// Test IMAP/SMTP and log in with a password or app-specific password.
    LoginWithPassword(OnboardingSubmission),
    /// Open the browser for OAuth2 PKCE authorization and finish login.
    StartOAuth2Login(OnboardingSubmission),
    /// Abort an in-flight OAuth2 loopback authorization flow.
    CancelOAuth2Login,
    /// Remove an account and its stored credentials.
    RemoveAccount(AccountId),
    /// Synchronize a single account's folders and mailboxes.
    SyncAccount(AccountId),
}
