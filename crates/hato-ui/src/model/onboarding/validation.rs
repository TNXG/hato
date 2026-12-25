//! Pure validation for onboarding fields: email syntax, ports, hosts, and credentials.
use super::OnboardingForm;
use crate::model::onboarding_presets::preset_defaults;

/// Returns the domain part of an address that contains `@` with a non-empty local part.
pub fn email_domain(email: &str) -> Option<&str> {
    let trimmed = email.trim();
    let (local, domain) = trimmed.rsplit_once('@')?;
    if local.is_empty() || domain.is_empty() || domain.chars().any(char::is_whitespace) {
        return None;
    }
    Some(domain.trim_end_matches('.'))
}

/// Basic, user-facing email syntax check: `local@domain.tld` with no spaces.
pub fn is_valid_email(email: &str) -> bool {
    let trimmed = email.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = trimmed.split('@');
    let Some(local) = parts.next() else {
        return false;
    };
    let Some(domain) = parts.next() else {
        return false;
    };
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    if domain.starts_with('.') || domain.ends_with('.') || !domain.contains('.') {
        return false;
    }
    domain.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

pub(super) fn parse_port(text: &str) -> Option<u16> {
    let port = text.trim().parse::<u16>().ok()?;
    (port > 0).then_some(port)
}

impl OnboardingForm {
    /// Whether the typed address is complete enough to reveal credentials and server options.
    pub fn shows_credentials(&self) -> bool {
        is_valid_email(&self.email.text)
    }

    /// Inline email syntax error, shown while typing an invalid non-empty address.
    pub fn email_error(&self) -> Option<&'static str> {
        let text = self.email.text.trim();
        if text.is_empty() || is_valid_email(text) {
            None
        } else {
            Some("请输入有效的邮箱地址")
        }
    }

    /// Inline validation message for the IMAP port buffer, when non-empty and invalid.
    pub fn imap_port_error(&self) -> Option<&'static str> {
        port_error(&self.imap_port.text, "请填写 IMAP 端口", "IMAP 端口无效")
    }

    /// Inline validation message for the SMTP port buffer, when non-empty and invalid.
    pub fn smtp_port_error(&self) -> Option<&'static str> {
        port_error(&self.smtp_port.text, "请填写 SMTP 端口", "SMTP 端口无效")
    }

    /// First blocking problem for a connection attempt; `None` means the form may submit.
    pub fn validation_error(&self) -> Option<&'static str> {
        if self.email.text.trim().is_empty() {
            return Some("请输入邮箱地址");
        }
        if !is_valid_email(&self.email.text) {
            return Some("请输入有效的邮箱地址");
        }
        if self.imap_host.text.trim().is_empty() {
            return Some("请填写 IMAP 主机");
        }
        if parse_port(&self.imap_port.text).is_none() {
            return Some("IMAP 端口无效");
        }
        if self.smtp_host.text.trim().is_empty() {
            return Some("请填写 SMTP 主机");
        }
        if parse_port(&self.smtp_port.text).is_none() {
            return Some("SMTP 端口无效");
        }
        let defaults = preset_defaults(self.preset);
        if self.use_oauth2 {
            if !defaults.supports_oauth2
                || defaults.auth_url.is_empty()
                || defaults.token_url.is_empty()
            {
                return Some("当前服务商不支持浏览器授权登录");
            }
            if self.oauth_client_id.text.trim().is_empty() {
                return Some("暂不支持浏览器授权登录，请改用密码登录");
            }
        } else if self.password.text.trim().is_empty() {
            return Some("请输入密码或授权码");
        }
        None
    }
}

fn port_error(text: &str, empty: &'static str, invalid: &'static str) -> Option<&'static str> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        Some(empty)
    } else if parse_port(trimmed).is_none() {
        Some(invalid)
    } else {
        None
    }
}
