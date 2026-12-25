#![forbid(unsafe_code)]
//! Rune GPU UI crate for hato.
//!
//! Layered as `theme` (tonal palettes and Lucide glyphs), `model` (state and effect intents),
//! `components` (reusable styled primitives), and `views` (desktop, mobile, compose, settings).
//! The root [`view`] is directly mountable by `rune::Runtime` and `rune::AppSpec`.

pub mod components;
pub mod model;
pub mod theme;
pub mod views;

pub use components::*;
pub use model::{
    AppState, OnboardingForm, OnboardingStep, OnboardingSubmission, Route, SettingsSection,
    UndoSendToast, UiEffect,
};
pub use theme::icons;
pub use theme::icons::*;
pub use theme::{ThemePalette, TonalZone, kit, palette};
pub use views::compose::{command_palette_overlay, composer_view, undo_send_toast};
pub use views::desktop::{
    TITLEBAR_HEIGHT, list_view, reader_view, sidebar_view, table_view, titlebar_view,
};
pub use views::mobile::{mobile_drawer_overlay, mobile_inbox_view, mobile_reader_view};
pub use views::onboarding::onboarding_view;
pub use views::settings::settings_view;
pub use views::{compose, desktop, mobile, onboarding, settings, view};
