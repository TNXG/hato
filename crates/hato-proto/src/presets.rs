//! Built-in provider presets with real IMAP/SMTP endpoints and OAuth2 metadata.

use hato_domain::{
    AccountServerConfig, AuthMethod, ImapConfig, OAuth2Config, ProviderPresetId, SmtpConfig,
    TlsMode,
};

/// OAuth2 authorization/token endpoints advertised by a provider preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OAuth2Endpoints {
    pub auth_url: &'static str,
    pub token_url: &'static str,
    pub scopes: &'static [&'static str],
}

/// Connection defaults for one provider shown in onboarding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderPreset {
    pub id: ProviderPresetId,
    pub display_name: &'static str,
    pub imap_host: &'static str,
    pub imap_port: u16,
    pub imap_tls: TlsMode,
    pub smtp_host: &'static str,
    pub smtp_port: u16,
    pub smtp_tls: TlsMode,
    pub oauth2: Option<OAuth2Endpoints>,
}

const GOOGLE_SCOPES: &[&str] = &[
    "https://mail.google.com/",
    "openid",
    "email",
];
const MICROSOFT_SCOPES: &[&str] = &[
    "openid",
    "email",
    "offline_access",
    "https://outlook.office.com/IMAP.AccessAsUser.All",
    "https://outlook.office.com/SMTP.Send",
    "https://graph.microsoft.com/Mail.ReadWrite",
    "https://graph.microsoft.com/Mail.Send",
];
const FASTMAIL_SCOPES: &[&str] = &["https://www.fastmail.com/dev/mail"];
const APPLE_SCOPES: &[&str] = &["name", "email"];
const QQ_SCOPES: &[&str] = &["get_user_info"];
const NETEASE_SCOPES: &[&str] = &[];

impl ProviderPreset {
    /// All presets in onboarding display order.
    pub fn all() -> Vec<Self> {
        ProviderPresetId::ALL.into_iter().map(Self::for_id).collect()
    }

    /// Look up the preset for a provider id.
    pub fn for_id(id: ProviderPresetId) -> Self {
        match id {
            ProviderPresetId::Gmail => Self {
                id,
                display_name: "Gmail",
                imap_host: "imap.gmail.com",
                imap_port: 993,
                imap_tls: TlsMode::ImplicitTls,
                smtp_host: "smtp.gmail.com",
                smtp_port: 465,
                smtp_tls: TlsMode::ImplicitTls,
                oauth2: Some(OAuth2Endpoints {
                    auth_url: "https://accounts.google.com/o/oauth2/v2/auth",
                    token_url: "https://oauth2.googleapis.com/token",
                    scopes: GOOGLE_SCOPES,
                }),
            },
            ProviderPresetId::Outlook => Self {
                id,
                display_name: "Outlook",
                imap_host: "outlook.office365.com",
                imap_port: 993,
                imap_tls: TlsMode::ImplicitTls,
                smtp_host: "smtp.office365.com",
                smtp_port: 587,
                smtp_tls: TlsMode::StartTls,
                oauth2: Some(OAuth2Endpoints {
                    auth_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
                    token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
                    scopes: MICROSOFT_SCOPES,
                }),
            },
            ProviderPresetId::Fastmail => Self {
                id,
                display_name: "Fastmail",
                imap_host: "imap.fastmail.com",
                imap_port: 993,
                imap_tls: TlsMode::ImplicitTls,
                smtp_host: "smtp.fastmail.com",
                smtp_port: 465,
                smtp_tls: TlsMode::ImplicitTls,
                oauth2: Some(OAuth2Endpoints {
                    auth_url: "https://api.fastmail.com/oauth/authorize",
                    token_url: "https://api.fastmail.com/oauth/token",
                    scopes: FASTMAIL_SCOPES,
                }),
            },
            ProviderPresetId::ICloud => Self {
                id,
                display_name: "iCloud",
                imap_host: "imap.mail.me.com",
                imap_port: 993,
                imap_tls: TlsMode::ImplicitTls,
                smtp_host: "smtp.mail.me.com",
                smtp_port: 587,
                smtp_tls: TlsMode::StartTls,
                oauth2: Some(OAuth2Endpoints {
                    auth_url: "https://appleid.apple.com/auth/authorize",
                    token_url: "https://appleid.apple.com/auth/token",
                    scopes: APPLE_SCOPES,
                }),
            },
            ProviderPresetId::QqMail => Self {
                id,
                display_name: "QQ 邮箱",
                imap_host: "imap.qq.com",
                imap_port: 993,
                imap_tls: TlsMode::ImplicitTls,
                smtp_host: "smtp.qq.com",
                smtp_port: 465,
                smtp_tls: TlsMode::ImplicitTls,
                oauth2: Some(OAuth2Endpoints {
                    auth_url: "https://graph.qq.com/oauth2.0/authorize",
                    token_url: "https://graph.qq.com/oauth2.0/token",
                    scopes: QQ_SCOPES,
                }),
            },
            ProviderPresetId::Netease163 => Self {
                id,
                display_name: "163 邮箱",
                imap_host: "imap.163.com",
                imap_port: 993,
                imap_tls: TlsMode::ImplicitTls,
                smtp_host: "smtp.163.com",
                smtp_port: 465,
                smtp_tls: TlsMode::ImplicitTls,
                oauth2: Some(OAuth2Endpoints {
                    auth_url: "https://reg.163.com/open/oauth2/authorize.do",
                    token_url: "https://reg.163.com/open/oauth2/token.do",
                    scopes: NETEASE_SCOPES,
                }),
            },
            ProviderPresetId::Custom => Self {
                id,
                display_name: "自定义",
                imap_host: "",
                imap_port: 993,
                imap_tls: TlsMode::ImplicitTls,
                smtp_host: "",
                smtp_port: 465,
                smtp_tls: TlsMode::ImplicitTls,
                oauth2: None,
            },
        }
    }

    /// Build an IMAP config from this preset.
    pub fn imap_config(&self) -> ImapConfig {
        ImapConfig {
            host: self.imap_host.to_owned(),
            port: self.imap_port,
            tls: self.imap_tls,
        }
    }

    /// Build an SMTP config from this preset.
    pub fn smtp_config(&self) -> SmtpConfig {
        SmtpConfig {
            host: self.smtp_host.to_owned(),
            port: self.smtp_port,
            tls: self.smtp_tls,
        }
    }

    /// Build an OAuth2 config using the supplied client credentials.
    pub fn oauth2_config(
        &self,
        client_id: impl Into<String>,
        client_secret: Option<String>,
    ) -> Option<OAuth2Config> {
        let endpoints = self.oauth2?;
        Some(OAuth2Config {
            provider_id: self.id.as_str().to_owned(),
            auth_url: endpoints.auth_url.to_owned(),
            token_url: endpoints.token_url.to_owned(),
            client_id: client_id.into(),
            client_secret,
            scopes: endpoints.scopes.iter().map(|scope| (*scope).to_owned()).collect(),
        })
    }

    /// Build a complete server configuration with the given auth method.
    pub fn server_config(&self, username: impl Into<String>, auth: AuthMethod) -> AccountServerConfig {
        AccountServerConfig {
            username: username.into(),
            imap: self.imap_config(),
            smtp: self.smtp_config(),
            auth,
        }
    }
}
