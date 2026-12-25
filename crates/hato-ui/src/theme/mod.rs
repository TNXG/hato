//! Tonal surface tokens for hato's four appearance schemes.
//!
//! Depth is expressed through tonal planes: Z1 sidebar, Z2 message list, Z3 reading paper.
//! Every pane lifts one step from the previous one instead of nesting cards.

pub mod icons;
mod palettes;

use hato_domain::ThemeMode;
use rune::Color;

/// Named tonal plane of the desktop and mobile layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TonalZone {
    /// Z1: navigation sidebar and mobile drawer.
    Sidebar,
    /// Z2: message list / table surface.
    List,
    /// Z3: lifted reading paper for the open message.
    Reading,
}

/// Resolved colours for one [`ThemeMode`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub sidebar: Color,
    pub list: Color,
    pub reading: Color,
    pub raised: Color,
    pub input: Color,
    pub hover: Color,
    pub selected: Color,
    pub border: Color,
    pub border_strong: Color,
    pub divider: Color,
    pub shadow: Color,
    pub scrim: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_ink: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub unread_dot: Color,
    pub badge_bg: Color,
}

impl ThemePalette {
    /// Surface colour for a tonal plane.
    pub fn surface(&self, zone: TonalZone) -> Color {
        match zone {
            TonalZone::Sidebar => self.sidebar,
            TonalZone::List => self.list,
            TonalZone::Reading => self.reading,
        }
    }
}

/// Resolves the palette for `mode`.
pub fn palette(mode: ThemeMode) -> ThemePalette {
    palettes::palette(mode)
}

/// Base rune-kit theme aligned with hato's tonal surfaces for kit widgets in composed views.
pub fn kit(mode: ThemeMode) -> rune_kit::Kit {
    let p = palette(mode);
    let mut kit = rune_kit::Kit::neutral(p.is_dark);
    kit.c.page = p.sidebar;
    kit.c.bg_base = p.list;
    kit.c.bg_deep = p.sidebar;
    kit.c.layer_01 = p.sidebar;
    kit.c.layer_02 = p.list;
    kit.c.layer_03 = p.reading;
    kit.c.layer_04 = p.raised;
    kit.c.text_base = p.text_primary;
    kit.c.text_muted = p.text_secondary;
    kit.c.text_faint = p.text_muted;
    kit.c.border_base = p.border;
    kit.c.border_muted = p.divider;
    kit.c.hover = p.hover;
    kit.c.pressed = p.selected;
    kit.blend_over = Some(p.list);
    kit
}
