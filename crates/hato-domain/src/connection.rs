#![forbid(unsafe_code)]
//! Server connection, authentication, provider preset, and sync-state models.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Transport security negotiation used by IMAP and SMTP connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TlsMode {
    /// TLS is negotiated immediately on connect (IMAP 993 / SMTP 465).
    #[default]
    ImplicitTls,
    /// Plain connection upgraded in-band via `STARTTLS` (IMAP 143 / SMTP 587).
    StartTls,
}

impl TlsMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ImplicitTls => "implicit_tls",
            Self::StartTls => "start_tls",
        }
    }

    pub const fn is_implicit(self) -> bool {
        matches!(self, Self::ImplicitTls)
    }
}

impl fmt::Display for TlsMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// OAuth2 authorization-code + PKCE endpoint configuration.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OAuth2Config {
    pub provider_id: String,
    pub auth_url: String,
    pub token_url: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub scopes: Vec<String>,
}

impl OAuth2Config {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.provider_id.trim().is_empty() {
            return Err(DomainError::EmptyField {
                field: "oauth2.provider_id",
            });
        }
        validate_url("oauth2.auth_url", &self.auth_url)?;
        validate_url("oauth2.token_url", &self.token_url)?;
        if self.client_id.trim().is_empty() {
            return Err(DomainError::EmptyField {
                field: "oauth2.client_id",
            });
        }
        if self.scopes.iter().any(|scope| scope.trim().is_empty()) {
            return Err(DomainError::InvalidSettings(
                "oauth2.scopes must not contain empty entries".to_owned(),
            ));
        }
        Ok(())
    }

    /// Space-delimited OAuth2 scope string for authorization requests.
    pub fn scope_string(&self) -> String {
        self.scopes.join(" ")
    }
}

/// How an account authenticates against its IMAP and SMTP servers.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "method", content = "config", rename_all = "snake_case")]
pub enum AuthMethod {
    /// Username plus password or app-specific password.
    #[default]
    Password,
    /// OAuth2 with SASL XOAUTH2 bearer access tokens.
    #[serde(rename = "oauth2")]
    OAuth2(OAuth2Config),
}

impl AuthMethod {
    pub const fn is_oauth2(&self) -> bool {
        matches!(self, Self::OAuth2(_))
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        match self {
            Self::Password => Ok(()),
            Self::OAuth2(config) => config.validate(),
        }
    }
}

/// Incoming IMAP server endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImapConfig {
    pub host: String,
    pub port: u16,
    pub tls: TlsMode,
}

impl Default for ImapConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 993,
            tls: TlsMode::ImplicitTls,
        }
    }
}

impl ImapConfig {
    pub fn validate(&self) -> Result<(), DomainError> {
        validate_host_port("imap.host", "imap.port", &self.host, self.port)
    }
}

/// Outgoing SMTP server endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub tls: TlsMode,
}

impl Default for SmtpConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 465,
            tls: TlsMode::ImplicitTls,
        }
    }
}

impl SmtpConfig {
    pub fn validate(&self) -> Result<(), DomainError> {
        validate_host_port("smtp.host", "smtp.port", &self.host, self.port)
    }
}

/// Full server and authentication configuration for an account.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AccountServerConfig {
    pub username: String,
    pub imap: ImapConfig,
    pub smtp: SmtpConfig,
    pub auth: AuthMethod,
}

impl AccountServerConfig {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.username.trim().is_empty() {
            return Err(DomainError::EmptyField {
                field: "server.username",
            });
        }
        self.imap.validate()?;
        self.smtp.validate()?;
        self.auth.validate()
    }
}

/// Built-in provider presets surfaced by onboarding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderPresetId {
    Gmail,
    Outlook,
    Fastmail,
    ICloud,
    #[serde(rename = "qq_mail")]
    QqMail,
    #[serde(rename = "netease_163")]
    Netease163,
    #[default]
    Custom,
}

impl ProviderPresetId {
    pub const ALL: [Self; 7] = [
        Self::Gmail,
        Self::Outlook,
        Self::Fastmail,
        Self::ICloud,
        Self::QqMail,
        Self::Netease163,
        Self::Custom,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gmail => "gmail",
            Self::Outlook => "outlook",
            Self::Fastmail => "fastmail",
            Self::ICloud => "icloud",
            Self::QqMail => "qq_mail",
            Self::Netease163 => "netease_163",
            Self::Custom => "custom",
        }
    }

    pub const fn is_custom(self) -> bool {
        matches!(self, Self::Custom)
    }
}

impl fmt::Display for ProviderPresetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Live synchronization status shown in onboarding and sidebar banners.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "state", content = "value", rename_all = "snake_case")]
pub enum SyncState {
    #[default]
    Idle,
    Connecting,
    Syncing { detail: String },
    WaitingOAuth { auth_url: String },
    Error(String),
}

impl SyncState {
    pub const fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    pub const fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Connecting | Self::Syncing { .. } | Self::WaitingOAuth { .. }
        )
    }

    pub const fn is_error(&self) -> bool {
        matches!(self, Self::Error(_))
    }
}

fn validate_host_port(
    host_field: &'static str,
    port_field: &'static str,
    host: &str,
    port: u16,
) -> Result<(), DomainError> {
    if host.trim().is_empty() {
        return Err(DomainError::EmptyField { field: host_field });
    }
    if host.chars().any(char::is_whitespace) {
        return Err(DomainError::InvalidSettings(format!(
            "{host_field} must not contain whitespace: {host}"
        )));
    }
    if port == 0 {
        return Err(DomainError::InvalidSettings(format!(
            "{port_field} must be greater than zero"
        )));
    }
    Ok(())
}

fn validate_url(field: &'static str, value: &str) -> Result<(), DomainError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DomainError::EmptyField { field });
    }
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err(DomainError::InvalidSettings(format!(
            "{field} must be an http(s) URL: {value}"
        )));
    }
    Ok(())
}
