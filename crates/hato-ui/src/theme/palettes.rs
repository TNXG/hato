//! Concrete palettes for the four Hato schemes.
//!
//! Core surface, line, ink, accent, and selection values mirror the design
//! tokens in `step2-style.html`; supporting tokens fit the same tonal family.

use std::sync::LazyLock;

use hato_domain::ThemeMode;
use rune::{Color, hex};

use super::ThemePalette;

static CLEAN_LIGHT: LazyLock<ThemePalette> = LazyLock::new(clean_light);
static GRAPHITE_SEAL: LazyLock<ThemePalette> = LazyLock::new(graphite_seal);
static WASHI_LIGHT: LazyLock<ThemePalette> = LazyLock::new(washi_light);
static SUMI_DARK: LazyLock<ThemePalette> = LazyLock::new(sumi_dark);

fn c(value: &str) -> Color {
    hex(value).expect("palette hex colour must be valid")
}

pub(super) fn palette(mode: ThemeMode) -> ThemePalette {
    match mode {
        ThemeMode::CleanLight => *CLEAN_LIGHT,
        ThemeMode::GraphiteSeal => *GRAPHITE_SEAL,
        ThemeMode::WashiLight => *WASHI_LIGHT,
        ThemeMode::SumiDark => *SUMI_DARK,
    }
}

/// 净白: crisp neutral paper, blue-ink accent.
fn clean_light() -> ThemePalette {
    ThemePalette {
        is_dark: false,
        sidebar: c("#F2F3F5"),
        list: c("#F7F8FA"),
        reading: c("#FFFFFF"),
        raised: c("#FFFFFF"),
        input: c("#FFFFFF"),
        hover: c("#17181C").alpha(0.05),
        selected: c("#255890").alpha(0.09),
        border: c("#E2E4E9"),
        border_strong: c("#CBD0D8"),
        divider: c("#ECEEF2"),
        shadow: Color::BLACK.alpha(0.16),
        scrim: Color::BLACK.alpha(0.35),
        text_primary: c("#17181C"),
        text_secondary: c("#4E525C"),
        text_muted: c("#636874"),
        accent: c("#255890"),
        accent_ink: c("#FFFFFF"),
        success: c("#1F683D"),
        warning: c("#9A5B13"),
        danger: c("#B82E26"),
        unread_dot: c("#255890"),
        badge_bg: c("#ECEEF2"),
    }
}

/// 石墨朱印: graphite paper with a cinnabar seal accent.
fn graphite_seal() -> ThemePalette {
    ThemePalette {
        is_dark: false,
        sidebar: c("#EFEFEF"),
        list: c("#F6F6F5"),
        reading: c("#FFFFFF"),
        raised: c("#FFFFFF"),
        input: c("#FFFFFF"),
        hover: c("#161618").alpha(0.05),
        selected: c("#B4452B").alpha(0.085),
        border: c("#E1E1E3"),
        border_strong: c("#C8C8CC"),
        divider: c("#EBEBED"),
        shadow: Color::BLACK.alpha(0.16),
        scrim: Color::BLACK.alpha(0.35),
        text_primary: c("#161618"),
        text_secondary: c("#4E4E54"),
        text_muted: c("#64646B"),
        accent: c("#B4452B"),
        accent_ink: c("#FFFFFF"),
        success: c("#1F683D"),
        warning: c("#9A5B13"),
        danger: c("#B82E26"),
        unread_dot: c("#B4452B"),
        badge_bg: c("#EBEBED"),
    }
}

/// 素笺: warm washi paper, indigo-slate accent.
fn washi_light() -> ThemePalette {
    ThemePalette {
        is_dark: false,
        sidebar: c("#F2EFE9"),
        list: c("#F8F6F1"),
        reading: c("#FCFBF8"),
        raised: c("#FDFCFA"),
        input: c("#F5F2ED"),
        hover: c("#1D1B18").alpha(0.05),
        selected: c("#264B73").alpha(0.09),
        border: c("#E3DFD6"),
        border_strong: c("#CCC6B9"),
        divider: c("#ECE8DF"),
        shadow: Color::BLACK.alpha(0.18),
        scrim: Color::BLACK.alpha(0.35),
        text_primary: c("#1D1B18"),
        text_secondary: c("#524D46"),
        text_muted: c("#666057"),
        accent: c("#264B73"),
        accent_ink: c("#FCFBF8"),
        success: c("#1F683D"),
        warning: c("#9A5B13"),
        danger: c("#B82E26"),
        unread_dot: c("#264B73"),
        badge_bg: c("#ECE8DF"),
    }
}

/// 深墨: clean graphite dark with lifted ink paper and sky-blue accent.
fn sumi_dark() -> ThemePalette {
    ThemePalette {
        is_dark: true,
        sidebar: c("#111214"),
        list: c("#17181B"),
        reading: c("#1E2024"),
        raised: c("#26282E"),
        input: c("#151619"),
        hover: c("#F0F1F4").alpha(0.06),
        selected: c("#6FA4DC").alpha(0.14),
        border: c("#F0F1F4").alpha(0.10),
        border_strong: c("#F0F1F4").alpha(0.20),
        divider: c("#F0F1F4").alpha(0.075),
        shadow: Color::BLACK.alpha(0.55),
        scrim: Color::BLACK.alpha(0.62),
        text_primary: c("#F0F1F4"),
        text_secondary: c("#A9ADB7"),
        text_muted: c("#8D929E"),
        accent: c("#6FA4DC"),
        accent_ink: c("#0E151E"),
        success: c("#57C082"),
        warning: c("#D9A441"),
        danger: c("#EB736C"),
        unread_dot: c("#6FA4DC"),
        badge_bg: c("#F0F1F4").alpha(0.06),
    }
}
