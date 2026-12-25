#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Visual theme palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    CleanLight,
    GraphiteSeal,
    WashiLight,
    SumiDark,
}

impl ThemeMode {
    pub const ALL: [Self; 4] = [
        Self::CleanLight,
        Self::GraphiteSeal,
        Self::WashiLight,
        Self::SumiDark,
    ];

    /// Stable snake_case storage value; legacy `washi_light` / `sumi_dark` are preserved.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CleanLight => "clean_light",
            Self::GraphiteSeal => "graphite_seal",
            Self::WashiLight => "washi_light",
            Self::SumiDark => "sumi_dark",
        }
    }

    /// Human-facing scheme name shown in appearance controls.
    pub const fn label(self) -> &'static str {
        match self {
            Self::CleanLight => "净白",
            Self::GraphiteSeal => "石墨朱印",
            Self::WashiLight => "素笺",
            Self::SumiDark => "深墨",
        }
    }

    pub const fn is_dark(self) -> bool {
        matches!(self, Self::SumiDark)
    }

    /// Quick light/dark toggle without session memory; the app state remembers the last light.
    pub const fn toggled(self) -> Self {
        match self {
            Self::SumiDark => Self::CleanLight,
            Self::CleanLight | Self::GraphiteSeal | Self::WashiLight => Self::SumiDark,
        }
    }
}

/// Reading and layout density.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    #[default]
    Spacious,
    Compact,
}

impl Density {
    pub const ALL: [Self; 2] = [Self::Spacious, Self::Compact];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Spacious => "spacious",
            Self::Compact => "compact",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Spacious => "宽松",
            Self::Compact => "紧凑",
        }
    }
}

/// Desktop reading layout mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesktopLayout {
    #[default]
    ThreePane,
    HorizontalTable,
}

impl DesktopLayout {
    pub const ALL: [Self; 2] = [Self::ThreePane, Self::HorizontalTable];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ThreePane => "three_pane",
            Self::HorizontalTable => "horizontal_table",
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::ThreePane => Self::HorizontalTable,
            Self::HorizontalTable => Self::ThreePane,
        }
    }
}

/// Underline text filter tabs above the message list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterTab {
    #[default]
    All,
    Unread,
    Starred,
    Attachments,
    Signed,
}

impl FilterTab {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Unread,
        Self::Starred,
        Self::Attachments,
        Self::Signed,
    ];

    /// Label shown on the underline tab.
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Unread => "未读",
            Self::Starred => "星标",
            Self::Attachments => "附件",
            Self::Signed => "已签名",
        }
    }
}

/// Preferred transport for OAuth-backed mailboxes. The app falls back to the
/// other transport when the preferred one is unavailable or fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OAuthSyncPreference {
    #[default]
    Auto,
    Http,
    ImapSmtp,
}

impl OAuthSyncPreference {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Http, Self::ImapSmtp];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Http => "http",
            Self::ImapSmtp => "imap_smtp",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "自动",
            Self::Http => "HTTP API",
            Self::ImapSmtp => "IMAP/SMTP",
        }
    }
}

/// Persisted application settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub density: Density,
    pub layout: DesktopLayout,
    pub block_remote_images: bool,
    pub undo_send_secs: u8,
    pub sidebar_collapsed: bool,
    /// Preferred width of the expanded desktop sidebar in logical points.
    pub sidebar_width: u16,
    /// Preferred width of the desktop message list pane in logical points.
    pub list_width: u16,
    /// Vertical split ratio (permille, 200..=800) for the top table in HorizontalTable layout.
    pub table_ratio_permille: u16,
    /// Preferred transport for syncing OAuth accounts (Gmail API / Microsoft Graph
    /// versus IMAP/SMTP). Non-OAuth accounts always use IMAP/SMTP.
    pub oauth_sync_preference: OAuthSyncPreference,
}

impl AppSettings {
    /// Largest accepted undo-send delay, in seconds.
    pub const MAX_UNDO_SEND_SECS: u8 = 30;
    pub const DEFAULT_SIDEBAR_WIDTH: u16 = 228;
    pub const MIN_SIDEBAR_WIDTH: u16 = 168;
    pub const MAX_SIDEBAR_WIDTH: u16 = 360;
    pub const DEFAULT_LIST_WIDTH: u16 = 356;
    pub const MIN_LIST_WIDTH: u16 = 240;
    pub const MAX_LIST_WIDTH: u16 = 560;
    pub const DEFAULT_TABLE_RATIO_PERMILLE: u16 = 500;
    pub const MIN_TABLE_RATIO_PERMILLE: u16 = 200;
    pub const MAX_TABLE_RATIO_PERMILLE: u16 = 800;

    pub fn validate(&self) -> Result<(), DomainError> {
        if self.undo_send_secs > Self::MAX_UNDO_SEND_SECS {
            return Err(DomainError::InvalidSettings(format!(
                "undo_send_secs must be at most {}, got {}",
                Self::MAX_UNDO_SEND_SECS,
                self.undo_send_secs
            )));
        }
        Ok(())
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::CleanLight,
            density: Density::Spacious,
            layout: DesktopLayout::ThreePane,
            block_remote_images: true,
            undo_send_secs: 5,
            sidebar_collapsed: false,
            sidebar_width: Self::DEFAULT_SIDEBAR_WIDTH,
            list_width: Self::DEFAULT_LIST_WIDTH,
            table_ratio_permille: Self::DEFAULT_TABLE_RATIO_PERMILLE,
            oauth_sync_preference: OAuthSyncPreference::Auto,
        }
    }
}

