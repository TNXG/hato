//! UI state for hato: loaded domain collections, navigation, overlays, and pure transitions.

use std::collections::HashMap;

use hato_domain::{
    Account, AccountId, AppSettings, DesktopLayout, Draft, FilterRule, FilterTab, Folder, FolderId,
    MessageDetail, MessageId, MessageSummary, RuleId, SyncState, Tag, TagId, ThemeMode,
};
use rune::TextEdit;
use crate::model::effects::UiEffect;
use crate::model::onboarding::{set_edit_text, OnboardingForm};
use crate::theme::{self, ThemePalette};

/// Page shown inside the settings center.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    /// Theme and layout preferences.
    Appearance,
    /// Connected accounts list and sync controls.
    Accounts,
    /// Local filter rules editor and instant inbox run.
    FilterRules,
}

/// Active top-level route of the app shell.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// First-launch or add-account login screen.
    Onboarding,
    /// Desktop three-pane or horizontal table mail view.
    Mail,
    /// Dedicated composer tab, including quoted-original replies.
    Compose(Draft),
    /// Settings center.
    Settings(SettingsSection),
}

/// Desktop pane divider currently being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveResize {
    Sidebar,
    List,
    Table,
}

/// Pending undo-send toast; the draft is sent when the countdown reaches zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoSendToast {
    pub draft: Draft,
    pub seconds_left: u8,
}

/// The older originals behind a collapsed message row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageCopies {
    pub older: Vec<MessageId>,
    /// Number of unread originals, including the visible representative if unread.
    pub unread_count: u32,
}

/// Full UI state for the hato shell.
#[derive(Debug, Clone, PartialEq)]
pub struct AppState {
    pub settings: AppSettings,
    /// Last light scheme selected, restored by the quick light/dark toggle.
    pub last_light_theme: ThemeMode,
    pub accounts: Vec<Account>,
    pub folders: Vec<Folder>,
    pub tags: Vec<Tag>,
    pub rules: Vec<FilterRule>,
    pub messages: Vec<MessageSummary>,
    /// Additional originals keyed by their newest visible message.
    pub duplicate_members: HashMap<MessageId, MessageCopies>,
    pub selected_message: Option<MessageDetail>,
    pub selected_folder: Option<FolderId>,
    pub selected_tag: Option<TagId>,
    pub selected_rule_id: Option<RuleId>,
    pub filter_tab: FilterTab,
    pub search_query: String,
    pub search_input: TextEdit,
    pub quotes_expanded: bool,
    pub status_notice: Option<String>,
    /// A failed read-state upload remains pending until the next retry.
    pub read_sync_error: Option<String>,
    pub active_route: Route,
    pub onboarding: OnboardingForm,
    pub sync_state: SyncState,
    pub compose_to: TextEdit,
    pub compose_cc: TextEdit,
    pub compose_subject: TextEdit,
    pub compose_body: TextEdit,
    pub rule_name_input: TextEdit,
    pub rule_value_input: TextEdit,
    pub collapsed_accounts: Vec<AccountId>,
    pub mobile_drawer_open: bool,
    pub swiped_row: Option<MessageId>,
    pub hovered_tooltip: Option<String>,
    pub active_resize: Option<ActiveResize>,
    pub command_palette_open: bool,
    pub command_palette_query: String,
    pub undo_send: Option<UndoSendToast>,
    pub pending_effects: Vec<UiEffect>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            settings: AppSettings::default(),
            last_light_theme: ThemeMode::CleanLight,
            accounts: Vec::new(),
            folders: Vec::new(),
            tags: Vec::new(),
            rules: Vec::new(),
            messages: Vec::new(),
            duplicate_members: HashMap::new(),
            selected_message: None,
            selected_folder: None,
            selected_tag: None,
            selected_rule_id: None,
            filter_tab: FilterTab::default(),
            search_query: String::new(),
            search_input: TextEdit::default(),
            quotes_expanded: false,
            status_notice: None,
            read_sync_error: None,
            active_route: Route::Mail,
            onboarding: OnboardingForm::default(),
            sync_state: SyncState::Idle,
            compose_to: TextEdit::default(),
            compose_cc: TextEdit::default(),
            compose_subject: TextEdit::default(),
            compose_body: TextEdit::default(),
            rule_name_input: TextEdit::default(),
            rule_value_input: TextEdit::default(),
            collapsed_accounts: Vec::new(),
            mobile_drawer_open: false,
            swiped_row: None,
            hovered_tooltip: None,
            active_resize: None,
            command_palette_open: false,
            command_palette_query: String::new(),
            undo_send: None,
            pending_effects: Vec::new(),
        }
    }
}

impl AppState {
    /// Mobile breakpoint in logical points (`width < 720.0`).
    pub const MOBILE_BREAKPOINT: f32 = 720.0;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_settings(settings: AppSettings) -> Self {
        let last_light_theme = if settings.theme.is_dark() {
            ThemeMode::CleanLight
        } else {
            settings.theme
        };
        Self {
            settings,
            last_light_theme,
            ..Self::default()
        }
    }

    /// Palette for the current theme.
    pub fn palette(&self) -> ThemePalette {
        theme::palette(self.settings.theme)
    }

    /// Whether `width` selects the mobile layout.
    pub fn is_mobile_width(width: f32) -> bool {
        width < Self::MOBILE_BREAKPOINT
    }

    /// Total unread originals across the loaded list, including collapsed copies.
    pub fn unread_count(&self) -> u32 {
        let visible = self.messages.iter().filter(|m| m.is_unread()).count() as u32;
        self.duplicate_members.values().fold(visible, |count, group| {
            count.saturating_add(group.unread_count.saturating_sub(1))
        })
    }

    /// Whether a non-empty search query is active.
    pub fn has_search_query(&self) -> bool {
        !self.search_query.trim().is_empty()
    }

    /// Close transient mobile surfaces when navigating.
    pub(crate) fn reset_transient(&mut self) {
        self.mobile_drawer_open = false;
        self.swiped_row = None;
        self.hovered_tooltip = None;
    }
    fn leave_reader(&mut self) {
        self.selected_message = None;
        self.quotes_expanded = false;
    }
    pub fn open_mail(&mut self) { self.active_route = Route::Mail; self.reset_transient(); }
    pub fn open_compose(&mut self, draft: Draft) {
        self.load_compose_inputs(&draft);
        self.active_route = Route::Compose(draft);
        self.reset_transient();
    }

    /// Return to the mail view, yielding the draft if a composer was open.
    pub fn close_compose(&mut self) -> Option<Draft> {
        if !matches!(self.active_route, Route::Compose(_)) {
            return None;
        }
        self.reset_transient();
        match std::mem::replace(&mut self.active_route, Route::Mail) {
            Route::Compose(draft) => Some(draft),
            _ => None,
        }
    }

    pub fn open_settings(&mut self, section: SettingsSection) {
        self.active_route = Route::Settings(section);
        self.prepare_rule_inputs();
        self.reset_transient();
    }

    pub fn set_filter_tab(&mut self, tab: FilterTab) {
        self.filter_tab = tab;
        self.swiped_row = None;
    }

    pub fn set_search_query(&mut self, query: impl Into<String>) {
        let query = query.into();
        set_edit_text(&mut self.search_input, query.clone());
        self.search_query = query;
        self.swiped_row = None;
    }

    pub fn select_message(&mut self, detail: MessageDetail) {
        self.selected_message = Some(detail);
        self.swiped_row = None;
        self.quotes_expanded = false;
    }

    pub fn clear_selected_message(&mut self) {
        self.leave_reader();
    }

    pub fn select_folder(&mut self, folder_id: impl Into<FolderId>) {
        self.selected_folder = Some(folder_id.into());
        self.selected_tag = None;
        self.clear_selected_message();
        self.swiped_row = None;
    }

    pub fn select_tag(&mut self, tag_id: impl Into<TagId>) {
        self.selected_tag = Some(tag_id.into());
        self.selected_folder = None;
        self.clear_selected_message();
        self.swiped_row = None;
    }

    /// Messages matching the selected folder/tag, filter tab, and search query.
    pub fn filtered_messages(&self) -> Vec<&MessageSummary> {
        let query = self.search_query.trim().to_lowercase();
        self.messages
            .iter()
            .filter(|message| {
                let in_folder = self.selected_folder.as_ref().is_none_or(|id| &message.folder_id == id);
                let matches_tag = self.selected_tag.as_ref().is_none_or(|id| message.has_tag(id));
                let matches_tab = match self.filter_tab {
                    FilterTab::All => true,
                    FilterTab::Unread => message.is_unread(),
                    FilterTab::Starred => message.is_starred,
                    FilterTab::Attachments => message.has_attachments,
                    FilterTab::Signed => message.pgp.is_verified(),
                };
                in_folder && matches_tag && matches_tab
                    && (query.is_empty() || message_matches(message, &query))
            })
            .collect()
    }

    pub fn open_mobile_drawer(&mut self) { self.mobile_drawer_open = true; }
    pub fn close_mobile_drawer(&mut self) { self.mobile_drawer_open = false; }
    pub fn toggle_mobile_drawer(&mut self) { self.mobile_drawer_open = !self.mobile_drawer_open; }
    pub fn swipe_row(&mut self, id: impl Into<MessageId>) { self.swiped_row = Some(id.into()); }
    pub fn clear_swiped_row(&mut self) { self.swiped_row = None; }
    pub fn set_hovered_tooltip(&mut self, id: Option<&str>) { self.hovered_tooltip = id.map(str::to_owned); }

    pub fn open_command_palette(&mut self) {
        self.command_palette_open = true;
        self.command_palette_query.clear();
    }
    pub fn close_command_palette(&mut self) {
        self.command_palette_open = false;
        self.command_palette_query.clear();
    }
    pub fn set_command_palette_query(&mut self, query: impl Into<String>) {
        self.command_palette_query = query.into();
    }
}

fn message_matches(message: &MessageSummary, query: &str) -> bool {
    let hit = |text: &str| text.to_lowercase().contains(query);
    hit(&message.subject)
        || hit(&message.snippet)
        || hit(&message.from.address)
        || message.from.name.as_deref().is_some_and(hit)
        || message.to.iter().chain(&message.cc).any(|addr| {
            hit(&addr.address) || addr.name.as_deref().is_some_and(hit)
        })
}

impl AppState {
    pub fn set_layout(&mut self, layout: DesktopLayout) {
        if self.settings.layout != layout {
            self.settings.layout = layout;
        }
    }

    pub fn sidebar_width(&self) -> f32 {
        f32::from(
            self.settings
                .sidebar_width
                .clamp(AppSettings::MIN_SIDEBAR_WIDTH, AppSettings::MAX_SIDEBAR_WIDTH),
        )
    }

    pub fn set_sidebar_width(&mut self, width: f32) {
        if width.is_finite() {
            self.settings.sidebar_width = width
                .round()
                .clamp(
                    f32::from(AppSettings::MIN_SIDEBAR_WIDTH),
                    f32::from(AppSettings::MAX_SIDEBAR_WIDTH),
                ) as u16;
        }
    }

    pub fn reset_sidebar_width(&mut self) {
        self.settings.sidebar_width = AppSettings::DEFAULT_SIDEBAR_WIDTH;
    }

    pub fn list_width(&self) -> f32 {
        f32::from(
            self.settings
                .list_width
                .clamp(AppSettings::MIN_LIST_WIDTH, AppSettings::MAX_LIST_WIDTH),
        )
    }

    pub fn set_list_width(&mut self, width: f32) {
        if width.is_finite() {
            self.settings.list_width = width
                .round()
                .clamp(
                    f32::from(AppSettings::MIN_LIST_WIDTH),
                    f32::from(AppSettings::MAX_LIST_WIDTH),
                ) as u16;
        }
    }

    pub fn reset_list_width(&mut self) {
        self.settings.list_width = AppSettings::DEFAULT_LIST_WIDTH;
    }

    pub fn table_ratio(&self) -> f32 {
        f32::from(self.settings.table_ratio_permille.clamp(
            AppSettings::MIN_TABLE_RATIO_PERMILLE,
            AppSettings::MAX_TABLE_RATIO_PERMILLE,
        )) / 1000.0
    }

    pub fn set_table_ratio(&mut self, ratio: f32) {
        if ratio.is_finite() {
            self.settings.table_ratio_permille = (ratio * 1000.0)
                .round()
                .clamp(
                    f32::from(AppSettings::MIN_TABLE_RATIO_PERMILLE),
                    f32::from(AppSettings::MAX_TABLE_RATIO_PERMILLE),
                ) as u16;
        }
    }

    pub fn reset_table_ratio(&mut self) {
        self.settings.table_ratio_permille = AppSettings::DEFAULT_TABLE_RATIO_PERMILLE;
    }
}
