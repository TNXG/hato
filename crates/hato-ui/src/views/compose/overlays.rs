//! Floating Ctrl+K command palette overlay and the undo-send toast.

use rune::tok::type_;
use rune::{El, Icon, col, el, icon, oklch, row, text};

use crate::components::divider;
use crate::model::{AppState, SettingsSection, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons::{
    ARCHIVE, FILTER, PANEL_LEFT_CLOSE, SEARCH, SETTINGS, SLIDERS, SPARKLES, UNDO,
};

struct PaletteCommand {
    id: &'static str,
    title: &'static str,
    shortcut: &'static str,
    glyph: &'static Icon,
    run: fn(&mut AppState),
}

const COMMANDS: [PaletteCommand; 6] = [
    PaletteCommand {
        id: "filter-rules",
        title: "打开过滤规则",
        shortcut: "⌘⇧F",
        glyph: &FILTER,
        run: run_open_rules,
    },
    PaletteCommand {
        id: "toggle-sidebar",
        title: "折叠/展开侧边栏",
        shortcut: "⌘B",
        glyph: &PANEL_LEFT_CLOSE,
        run: run_toggle_sidebar,
    },
    PaletteCommand {
        id: "toggle-layout",
        title: "切换三栏/上下表格",
        shortcut: "⌘⇧L",
        glyph: &SLIDERS,
        run: run_toggle_layout,
    },
    PaletteCommand {
        id: "toggle-theme",
        title: "切换浅色/暗色主题",
        shortcut: "⌘⇧T",
        glyph: &SPARKLES,
        run: run_toggle_theme,
    },
    PaletteCommand {
        id: "archive-current",
        title: "归档当前邮件",
        shortcut: "E",
        glyph: &ARCHIVE,
        run: run_archive_current,
    },
    PaletteCommand {
        id: "open-settings",
        title: "打开设置",
        shortcut: "⌘,",
        glyph: &SETTINGS,
        run: run_open_settings,
    },
];

fn run_open_rules(state: &mut AppState) {
    state.open_settings(SettingsSection::FilterRules);
    state.close_command_palette();
}

fn run_toggle_sidebar(state: &mut AppState) {
    state.toggle_sidebar();
    state.queue_effect(UiEffect::SaveSettings);
    state.close_command_palette();
}

fn run_toggle_layout(state: &mut AppState) {
    state.toggle_layout();
    state.queue_effect(UiEffect::SaveSettings);
    state.close_command_palette();
}

fn run_toggle_theme(state: &mut AppState) {
    state.toggle_theme();
    state.queue_effect(UiEffect::SaveSettings);
    state.close_command_palette();
}

fn run_archive_current(state: &mut AppState) {
    if let Some(detail) = &state.selected_message {
        let id = detail.summary.id.clone();
        state.queue_effect(UiEffect::ArchiveMessage(id));
    } else {
        state.status_notice = Some("请先选择一封邮件".to_owned());
    }
    state.close_command_palette();
}

fn run_open_settings(state: &mut AppState) {
    state.open_settings(SettingsSection::FilterRules);
    state.close_command_palette();
}

/// Z3 floating command palette with a dimmed scrim and live-filtered mail commands.
pub fn command_palette_overlay(state: &AppState, p: &ThemePalette) -> El {
    let query = state.command_palette_query.trim();
    let query_label = if query.is_empty() {
        "输入命令或搜索邮件".to_owned()
    } else {
        query.to_owned()
    };
    let query_color = if query.is_empty() { p.text_muted } else { p.text_primary };
    let needle = query.to_lowercase();
    let mut results = col().key("cmdk-results").w_full().gap(2.0).py(6.0).px(6.0);
    let mut matched = 0usize;
    for command in &COMMANDS {
        let title_lower = command.title.to_lowercase();
        let shortcut_lower = command.shortcut.to_lowercase();
        if needle.is_empty()
            || title_lower.contains(&needle)
            || shortcut_lower.contains(&needle)
        {
            results = results.child(command_row(command, p));
            matched += 1;
        }
    }
    if matched == 0 {
        results = results.child(
            row()
                .key("cmdk-empty")
                .w_full()
                .justify_center()
                .py(16.0)
                .child(text("没有匹配的命令").font(type_::BODY).color(p.text_muted)),
        );
    }
    let query_bar = row()
        .key("cmdk-query-bar")
        .w_full()
        .h(52.0)
        .items_center()
        .gap(10.0)
        .px(16.0)
        .child(icon(&SEARCH, 16.0).color(p.text_secondary))
        .child(
            text(query_label)
                .key("cmdk-query-text")
                .font(type_::BODY)
                .color(query_color)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            row()
                .key("cmdk-esc-hint")
                .w_fit()
                .px(6.0)
                .py(2.0)
                .radius(5.0)
                .fill(p.input)
                .border(1.0, p.border)
                .child(text("Esc").font(type_::LABEL).color(p.text_muted)),
        );
    let panel = col()
        .key("cmdk-panel")
        .w(560.0)
        .max_w_frac(0.92)
        .radius(14.0)
        .fill(p.reading)
        .border(1.0, p.border)
        .shadow(14.0, 36.0, p.shadow)
        .child(query_bar)
        .child(divider(p))
        .child(results);
    col()
        .key("cmdk-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .pt(96.0)
        .child(
            el()
                .key("cmdk-scrim")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(p.scrim)
                .on_press(|s: &mut AppState| s.close_command_palette()),
        )
        .child(panel)
}

fn command_row(command: &PaletteCommand, p: &ThemePalette) -> El {
    let run = command.run;
    let id = command.id;
    row()
        .key(format!("cmdk-cmd-{id}"))
        .role("button")
        .label(command.title)
        .w_full()
        .items_center()
        .gap(10.0)
        .px(12.0)
        .py(9.0)
        .radius(8.0)
        .hover(p.hover)
        .press(p.selected)
        .child(icon(command.glyph, 16.0).color(p.text_secondary))
        .child(
            text(command.title)
                .font(type_::BODY)
                .color(p.text_primary)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(text(command.shortcut).font(type_::LABEL).color(p.text_muted))
        .on_press(move |s: &mut AppState| run(s))
}

/// Floating dark toast while a sent draft is still cancellable; `None` when nothing is pending.
pub fn undo_send_toast(state: &AppState, p: &ThemePalette) -> Option<El> {
    let toast = state.undo_send.as_ref()?;
    let seconds = toast.seconds_left;
    let surface = if p.is_dark { p.raised } else { oklch(0.24, 0.008, 70.0) };
    let ink = oklch(0.96, 0.003, 85.0);
    let countdown = format!("{seconds} 秒后发送");
    let undo_button = row()
        .key("undo-send-button")
        .role("button")
        .label("撤销发送")
        .w_fit()
        .h(30.0)
        .items_center()
        .gap(6.0)
        .px(10.0)
        .radius(7.0)
        .fill(ink.alpha(0.14))
        .border(1.0, ink.alpha(0.26))
        .hover(ink.alpha(0.10))
        .press(ink.alpha(0.22))
        .child(icon(&UNDO, 14.0).color(ink))
        .child(text("撤销发送").font(type_::LABEL).color(ink))
        .on_press(|s: &mut AppState| {
            if let Some(draft) = s.cancel_undo_send() {
                s.open_compose(draft);
            }
        });
    Some(
        row()
            .key("undo-send-toast")
            .pin(None, None, Some(24.0), Some(24.0))
            .w_fit()
            .items_center()
            .gap(12.0)
            .px(14.0)
            .py(10.0)
            .radius(12.0)
            .fill(surface)
            .border(1.0, ink.alpha(0.10))
            .shadow(8.0, 24.0, p.shadow)
            .child(icon(&UNDO, 15.0).color(ink))
            .child(text(countdown).font(type_::LABEL).color(ink))
            .child(undo_button),
    )
}
