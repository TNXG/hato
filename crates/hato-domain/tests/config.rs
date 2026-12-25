#![forbid(unsafe_code)]

use hato_domain::*;
use serde_json::json;

#[test]
fn theme_modes_default_order_labels_and_storage_values() {
    assert_eq!(ThemeMode::default(), ThemeMode::CleanLight);
    assert_eq!(
        ThemeMode::ALL,
        [
            ThemeMode::CleanLight,
            ThemeMode::GraphiteSeal,
            ThemeMode::WashiLight,
            ThemeMode::SumiDark,
        ]
    );
    let labels: Vec<&str> = ThemeMode::ALL.iter().map(|mode| mode.label()).collect();
    assert_eq!(labels, vec!["净白", "石墨朱印", "素笺", "深墨"]);
    assert_eq!(ThemeMode::CleanLight.as_str(), "clean_light");
    assert_eq!(ThemeMode::GraphiteSeal.as_str(), "graphite_seal");
    assert_eq!(ThemeMode::WashiLight.as_str(), "washi_light");
    assert_eq!(ThemeMode::SumiDark.as_str(), "sumi_dark");
    assert!(!ThemeMode::CleanLight.is_dark());
    assert!(!ThemeMode::GraphiteSeal.is_dark());
    assert!(!ThemeMode::WashiLight.is_dark());
    assert!(ThemeMode::SumiDark.is_dark());
    assert_eq!(ThemeMode::CleanLight.toggled(), ThemeMode::SumiDark);
    assert_eq!(ThemeMode::GraphiteSeal.toggled(), ThemeMode::SumiDark);
    assert_eq!(ThemeMode::WashiLight.toggled(), ThemeMode::SumiDark);
    assert_eq!(ThemeMode::SumiDark.toggled(), ThemeMode::CleanLight);
}

#[test]
fn theme_modes_keep_legacy_snake_case_json() {
    let legacy_washi: ThemeMode = serde_json::from_str("\"washi_light\"").expect("washi");
    let legacy_sumi: ThemeMode = serde_json::from_str("\"sumi_dark\"").expect("sumi");
    assert_eq!(legacy_washi, ThemeMode::WashiLight);
    assert_eq!(legacy_sumi, ThemeMode::SumiDark);
    for mode in ThemeMode::ALL {
        let encoded = serde_json::to_string(&mode).expect("encode");
        assert_eq!(encoded, format!("\"{}\"", mode.as_str()));
        let decoded: ThemeMode = serde_json::from_str(&encoded).expect("decode");
        assert_eq!(decoded, mode);
    }
}

#[test]
fn density_defaults_and_roundtrips() {
    assert_eq!(Density::default(), Density::Spacious);
    assert_eq!(Density::ALL, [Density::Spacious, Density::Compact]);
    assert_eq!(Density::Spacious.as_str(), "spacious");
    assert_eq!(Density::Compact.as_str(), "compact");
    assert_eq!(Density::Spacious.label(), "宽松");
    assert_eq!(Density::Compact.label(), "紧凑");
    let compact = AppSettings {
        density: Density::Compact,
        ..AppSettings::default()
    };
    let encoded = serde_json::to_string(&compact).expect("encode");
    let decoded: AppSettings = serde_json::from_str(&encoded).expect("decode");
    assert_eq!(decoded, compact);
}

#[test]
fn legacy_settings_json_defaults_new_fields() {
    let legacy = json!({
        "theme": "washi_light",
        "layout": "three_pane",
        "block_remote_images": false,
        "undo_send_secs": 9,
        "sidebar_collapsed": true,
    });
    let parsed: AppSettings = serde_json::from_value(legacy).expect("legacy settings");
    assert_eq!(parsed.theme, ThemeMode::WashiLight);
    assert_eq!(parsed.density, Density::Spacious);
    assert_eq!(parsed.layout, DesktopLayout::ThreePane);
    assert!(!parsed.block_remote_images);
    assert_eq!(parsed.undo_send_secs, 9);
    assert!(parsed.sidebar_collapsed);

    let old_dark: AppSettings =
        serde_json::from_value(json!({ "theme": "sumi_dark" })).expect("old dark");
    assert_eq!(old_dark.theme, ThemeMode::SumiDark);
    assert_eq!(old_dark.density, Density::Spacious);
    assert_eq!(old_dark.undo_send_secs, AppSettings::default().undo_send_secs);

    let new_fields: AppSettings = serde_json::from_value(json!({
        "theme": "graphite_seal",
        "density": "compact",
    }))
    .expect("new settings");
    assert_eq!(new_fields.theme, ThemeMode::GraphiteSeal);
    assert_eq!(new_fields.density, Density::Compact);
    assert_eq!(new_fields.layout, DesktopLayout::ThreePane);
    assert_eq!(new_fields.oauth_sync_preference, OAuthSyncPreference::Auto);
}

#[test]
fn oauth_sync_preferences_roundtrip_and_are_stable() {
    assert_eq!(OAuthSyncPreference::default(), OAuthSyncPreference::Auto);
    assert_eq!(
        OAuthSyncPreference::ALL,
        [
            OAuthSyncPreference::Auto,
            OAuthSyncPreference::Http,
            OAuthSyncPreference::ImapSmtp,
        ]
    );
    assert_eq!(OAuthSyncPreference::Auto.label(), "自动");
    assert_eq!(OAuthSyncPreference::Http.label(), "HTTP API");
    assert_eq!(OAuthSyncPreference::ImapSmtp.label(), "IMAP/SMTP");
    for pref in OAuthSyncPreference::ALL {
        let json = serde_json::to_string(&pref).expect("encode preference");
        assert_eq!(json, format!("\"{}\"", pref.as_str()));
        let decoded: OAuthSyncPreference = serde_json::from_str(&json).expect("decode preference");
        assert_eq!(decoded, pref);
    }
    let settings = AppSettings {
        oauth_sync_preference: OAuthSyncPreference::ImapSmtp,
        ..AppSettings::default()
    };
    let encoded = serde_json::to_string(&settings).expect("encode settings");
    let decoded: AppSettings = serde_json::from_str(&encoded).expect("decode settings");
    assert_eq!(decoded.oauth_sync_preference, OAuthSyncPreference::ImapSmtp);
}

#[test]
fn desktop_layouts_default_and_toggle() {
    assert_eq!(DesktopLayout::default(), DesktopLayout::ThreePane);
    assert_eq!(DesktopLayout::ALL.len(), 2);
    assert_eq!(
        DesktopLayout::ThreePane.toggled(),
        DesktopLayout::HorizontalTable
    );
    assert_eq!(
        DesktopLayout::HorizontalTable.toggled(),
        DesktopLayout::ThreePane
    );
    assert_eq!(DesktopLayout::HorizontalTable.as_str(), "horizontal_table");
}

#[test]
fn filter_tabs_have_required_labels_in_order() {
    assert_eq!(FilterTab::default(), FilterTab::All);
    let labels: Vec<&str> = FilterTab::ALL.iter().map(|tab| tab.label()).collect();
    assert_eq!(labels, vec!["全部", "未读", "星标", "附件", "已签名"]);
}

#[test]
fn default_settings_are_safe_and_light() {
    let settings = AppSettings::default();
    assert_eq!(settings.theme, ThemeMode::CleanLight);
    assert_eq!(settings.density, Density::Spacious);
    assert_eq!(settings.layout, DesktopLayout::ThreePane);
    assert!(settings.block_remote_images);
    assert_eq!(settings.undo_send_secs, 5);
    assert!(!settings.sidebar_collapsed);
    assert_eq!(settings.oauth_sync_preference, OAuthSyncPreference::Auto);
    assert!(settings.validate().is_ok());
}

#[test]
fn undo_send_boundary_is_validated() {
    let zero = AppSettings {
        undo_send_secs: 0,
        ..AppSettings::default()
    };
    assert!(zero.validate().is_ok());
    let max = AppSettings {
        undo_send_secs: AppSettings::MAX_UNDO_SEND_SECS,
        ..AppSettings::default()
    };
    assert!(max.validate().is_ok());
    let too_high = AppSettings {
        undo_send_secs: AppSettings::MAX_UNDO_SEND_SECS + 1,
        ..AppSettings::default()
    };
    let err = too_high.validate().unwrap_err();
    assert!(matches!(err, DomainError::InvalidSettings(_)));
    assert!(err.to_string().contains("undo_send_secs"));
}
