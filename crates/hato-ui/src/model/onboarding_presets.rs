//! Static provider presets, OAuth2 defaults, email detection, and auth guidance text.
use hato_domain::{OAuthSyncPreference, ProviderPresetId, TlsMode};

pub use crate::model::builtin_oauth::{builtin_oauth_client_id, builtin_oauth_client_secret};

/// Static server endpoints and OAuth2 metadata for one provider preset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetDefaults {
    pub label: &'static str,
    pub imap_host: &'static str,
    pub imap_port: u16,
    pub imap_tls: TlsMode,
    pub smtp_host: &'static str,
    pub smtp_port: u16,
    pub smtp_tls: TlsMode,
    pub auth_url: &'static str,
    pub token_url: &'static str,
    pub scopes: &'static [&'static str],
    pub supports_oauth2: bool,
}

const OUTLOOK_IMAP_SCOPES: &[&str] = &[
    "openid",
    "email",
    "offline_access",
    "https://outlook.office.com/IMAP.AccessAsUser.All",
    "https://outlook.office.com/SMTP.Send",
];
const OUTLOOK_HTTP_SCOPES: &[&str] = &[
    "openid",
    "email",
    "offline_access",
    "https://graph.microsoft.com/Mail.ReadWrite",
    "https://graph.microsoft.com/Mail.Send",
];

/// OAuth scopes for a provider under the selected sync preference.
///
/// Microsoft Entra rejects a single token request that mixes
/// `outlook.office.com` and `graph.microsoft.com` resource scopes, so the
/// Outlook login requests one resource set according to the preference.
pub fn oauth_scopes_for_preference(
    preset: ProviderPresetId,
    preference: OAuthSyncPreference,
) -> Vec<&'static str> {
    match (preset, preference) {
        (ProviderPresetId::Outlook, OAuthSyncPreference::ImapSmtp) => {
            OUTLOOK_IMAP_SCOPES.to_vec()
        }
        (ProviderPresetId::Outlook, OAuthSyncPreference::Auto | OAuthSyncPreference::Http) => {
            OUTLOOK_HTTP_SCOPES.to_vec()
        }
        _ => preset_defaults(preset).scopes.to_vec(),
    }
}

/// Provider endpoints for `preset`.
pub fn preset_defaults(preset: ProviderPresetId) -> PresetDefaults {
    match preset {
        ProviderPresetId::Gmail => PresetDefaults {
            label: "Gmail",
            imap_host: "imap.gmail.com",
            imap_port: 993,
            imap_tls: TlsMode::ImplicitTls,
            smtp_host: "smtp.gmail.com",
            smtp_port: 465,
            smtp_tls: TlsMode::ImplicitTls,
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth",
            token_url: "https://oauth2.googleapis.com/token",
            scopes: &["https://mail.google.com/", "openid", "email"],
            supports_oauth2: true,
        },
        ProviderPresetId::Outlook => PresetDefaults {
            label: "Outlook",
            imap_host: "outlook.office365.com",
            imap_port: 993,
            imap_tls: TlsMode::ImplicitTls,
            smtp_host: "smtp.office365.com",
            smtp_port: 587,
            smtp_tls: TlsMode::StartTls,
            auth_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            scopes: OUTLOOK_IMAP_SCOPES,
            supports_oauth2: true,
        },
        ProviderPresetId::Fastmail => PresetDefaults {
            label: "Fastmail",
            imap_host: "imap.fastmail.com",
            imap_port: 993,
            imap_tls: TlsMode::ImplicitTls,
            smtp_host: "smtp.fastmail.com",
            smtp_port: 465,
            smtp_tls: TlsMode::ImplicitTls,
            auth_url: "https://api.fastmail.com/oauth/authorize",
            token_url: "https://api.fastmail.com/oauth/token",
            scopes: &["email:read", "email:write", "offline_access"],
            supports_oauth2: true,
        },
        ProviderPresetId::ICloud => PresetDefaults {
            label: "iCloud",
            imap_host: "imap.mail.me.com",
            imap_port: 993,
            imap_tls: TlsMode::ImplicitTls,
            smtp_host: "smtp.mail.me.com",
            smtp_port: 587,
            smtp_tls: TlsMode::StartTls,
            auth_url: "",
            token_url: "",
            scopes: &[],
            supports_oauth2: false,
        },
        ProviderPresetId::QqMail => PresetDefaults {
            label: "QQ 邮箱",
            imap_host: "imap.qq.com",
            imap_port: 993,
            imap_tls: TlsMode::ImplicitTls,
            smtp_host: "smtp.qq.com",
            smtp_port: 465,
            smtp_tls: TlsMode::ImplicitTls,
            auth_url: "",
            token_url: "",
            scopes: &[],
            supports_oauth2: false,
        },
        ProviderPresetId::Netease163 => PresetDefaults {
            label: "163 邮箱",
            imap_host: "imap.163.com",
            imap_port: 993,
            imap_tls: TlsMode::ImplicitTls,
            smtp_host: "smtp.163.com",
            smtp_port: 465,
            smtp_tls: TlsMode::ImplicitTls,
            auth_url: "",
            token_url: "",
            scopes: &[],
            supports_oauth2: false,
        },
        ProviderPresetId::Custom => PresetDefaults {
            label: "自定义",
            imap_host: "",
            imap_port: 993,
            imap_tls: TlsMode::ImplicitTls,
            smtp_host: "",
            smtp_port: 465,
            smtp_tls: TlsMode::ImplicitTls,
            auth_url: "",
            token_url: "",
            scopes: &[],
            supports_oauth2: false,
        },
    }
}


/// Detects a built-in provider preset from the email address domain.
pub fn detect_preset_for_email(email: &str) -> Option<ProviderPresetId> {
    let (_, domain) = email.trim().rsplit_once('@')?;
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    match domain.as_str() {
        "gmail.com" | "googlemail.com" => Some(ProviderPresetId::Gmail),
        "outlook.com" | "hotmail.com" | "live.com" | "msn.com" => {
            Some(ProviderPresetId::Outlook)
        }
        "fastmail.com" | "fastmail.fm" => Some(ProviderPresetId::Fastmail),
        "icloud.com" | "me.com" | "mac.com" => Some(ProviderPresetId::ICloud),
        "qq.com" | "foxmail.com" => Some(ProviderPresetId::QqMail),
        "163.com" | "126.com" | "yeah.net" | "yeah.com" => Some(ProviderPresetId::Netease163),
        _ => None,
    }
}

/// Concise Chinese credential guidance for the selected provider and auth mode.
pub fn provider_auth_hint(
    preset: ProviderPresetId,
    use_oauth2: bool,
    has_builtin_id: bool,
) -> &'static str {
    match preset {
        ProviderPresetId::Gmail if use_oauth2 && has_builtin_id => {
            "点击下方「连接」，将在浏览器中打开 Google 授权页面。"
        }
        ProviderPresetId::Gmail if use_oauth2 => {
            "暂不支持浏览器授权，请改用应用专用密码登录。"
        }
        ProviderPresetId::Gmail => {
            "Gmail 需开启两步验证后生成「应用专用密码」作为邮箱密码。"
        }
        ProviderPresetId::Outlook if use_oauth2 && has_builtin_id => {
            "点击下方「连接」，将在浏览器中打开 Microsoft 授权页面。"
        }
        ProviderPresetId::Outlook if use_oauth2 => {
            "暂不支持浏览器授权，请改用应用密码登录。"
        }
        ProviderPresetId::Outlook if has_builtin_id => {
            "可在账户安全设置中创建「应用密码」，或切换为浏览器授权登录。"
        }
        ProviderPresetId::Outlook => {
            "Outlook 需在账户安全设置中创建「应用密码」作为邮箱密码。"
        }
        ProviderPresetId::Fastmail if use_oauth2 && has_builtin_id => {
            "点击下方「连接」，将在浏览器中打开 Fastmail 授权页面。"
        }
        ProviderPresetId::Fastmail if use_oauth2 => {
            "暂不支持浏览器授权，请改用应用密码登录。"
        }
        ProviderPresetId::Fastmail => {
            "Fastmail 需在设置 → 隐私与安全中创建「应用密码」作为邮箱密码。"
        }
        ProviderPresetId::ICloud => {
            "iCloud 邮箱需在 Apple ID 账户安全中生成「App 专用密码」作为邮箱密码。"
        }
        ProviderPresetId::QqMail => {
            "QQ 邮箱需在网页版设置中开启 IMAP/SMTP 服务，并使用 16 位授权码作为密码。"
        }
        ProviderPresetId::Netease163 => {
            "163 邮箱需开启 IMAP/SMTP 服务，并使用客户端授权密码作为邮箱密码。"
        }
        ProviderPresetId::Custom => {
            "请填写 IMAP 与 SMTP 服务器地址、端口与邮箱密码。"
        }
    }
}

/// Short detection note describing how a provider authenticates.
pub fn preset_detect_note(preset: ProviderPresetId) -> &'static str {
    match preset {
        ProviderPresetId::Gmail => "支持浏览器授权或应用专用密码",
        ProviderPresetId::Outlook => "支持浏览器授权或应用密码",
        ProviderPresetId::Fastmail => "支持浏览器授权或应用密码",
        ProviderPresetId::ICloud => "使用 App 专用密码登录",
        ProviderPresetId::QqMail => "使用授权码登录",
        ProviderPresetId::Netease163 => "使用客户端授权密码登录",
        ProviderPresetId::Custom => "请填写服务器信息",
    }
}

/// Password/authorization-code field label and placeholder for `preset`.
pub fn credential_field(preset: ProviderPresetId) -> (&'static str, &'static str) {
    match preset {
        ProviderPresetId::Gmail => ("密码 / 应用专用密码", "输入密码或应用专用密码"),
        ProviderPresetId::Outlook => ("密码 / 应用专用密码", "输入密码或应用专用密码"),
        ProviderPresetId::Fastmail => ("应用密码", "输入 Fastmail 应用密码"),
        ProviderPresetId::ICloud => ("App 专用密码", "输入 App 专用密码"),
        ProviderPresetId::QqMail => ("授权码", "输入 16 位授权码"),
        ProviderPresetId::Netease163 => ("授权码", "输入客户端授权密码"),
        ProviderPresetId::Custom => ("密码 / 授权码", "输入邮箱密码或授权码"),
    }
}

/// One-line provider description shown on provider tiles.
pub fn preset_tagline(preset: ProviderPresetId) -> &'static str {
    match preset {
        ProviderPresetId::Gmail => "Google 邮箱，支持浏览器授权与应用专用密码",
        ProviderPresetId::Outlook => "Microsoft 365 / Hotmail，支持浏览器授权与应用密码",
        ProviderPresetId::Fastmail => "Fastmail 托管邮箱，支持浏览器授权与应用密码",
        ProviderPresetId::ICloud => "Apple iCloud 邮箱，使用 App 专用密码",
        ProviderPresetId::QqMail => "QQ 邮箱，使用 16 位授权码登录",
        ProviderPresetId::Netease163 => "网易 163 邮箱，使用客户端授权密码",
        ProviderPresetId::Custom => "手动配置邮件服务器",
    }
}

/// Two-character monogram for a provider tile badge.
pub fn preset_monogram(preset: ProviderPresetId) -> &'static str {
    match preset {
        ProviderPresetId::Gmail => "G",
        ProviderPresetId::Outlook => "O",
        ProviderPresetId::Fastmail => "F",
        ProviderPresetId::ICloud => "i",
        ProviderPresetId::QqMail => "Q",
        ProviderPresetId::Netease163 => "N",
        ProviderPresetId::Custom => "+",
    }
}
