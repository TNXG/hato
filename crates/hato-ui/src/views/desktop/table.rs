//! Z2 Thunderbird-style high-density mail table for the HorizontalTable desktop layout.
//! Search, filter bar, and segmented view switcher sit above a fixed header and dense rows.

use hato_domain::{DesktopLayout, FilterTab, MessageSummary};
use rune::tok::type_;
use rune::{Color, El, ScrollSpec, col, el, icon, row, text};
use rune_kit::TextInput;

use super::density::{Metrics, metrics};
use super::list::row_subject;
use crate::components::{divider, underline_filter_tab};
use crate::model::{AppState, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons;

const COL_STAR: f32 = 18.0;
const COL_SENDER: f32 = 168.0;
const COL_ATTACH: f32 = 46.0;
const COL_TIME: f32 = 58.0;

/// Z2 high-density mail table for the HorizontalTable desktop layout.
pub fn table_view(state: &AppState, p: &ThemePalette) -> El {
    let messages = state.filtered_messages();
    let m = metrics(state);
    col()
        .key("table-pane")
        .grow(1.0).h_full().min_w(0.0).min_h(0.0)
        .fill(p.list).border(1.0, p.border)
        .child(top_search(state, &m, p))
        .child(filter_bar(state, &m, p))
        .child(header_row(&m, p))
        .child(divider(p))
        .child(table_rows(&messages, state, &m, p))
        .child(divider(p))
        .child(vim_status_bar(&m, p))
}

fn top_search(state: &AppState, m: &Metrics, p: &ThemePalette) -> El {
    let kit = crate::theme::kit(state.settings.theme);
    let input = TextInput::new(&state.search_input)
        .placeholder("搜索邮件")
        .label("搜索邮件")
        .width(None)
        .leading_icon(&icons::SEARCH)
        .clear_button()
        .on_edit(|s: &mut AppState| &mut s.search_input)
        .on_change(|s: &mut AppState, _| s.sync_search_from_input())
        .build(&kit)
        .key("table-search")
        .w_full()
        .min_w(0.0);
    row().key("table-search-wrap").w_full().px(m.table_px).pt(m.table_bar_py).fill(p.list).child(input)
}

fn filter_bar(state: &AppState, m: &Metrics, p: &ThemePalette) -> El {
    let mut tabs = row().key("table-filter-tabs").items_center().gap(2.0);
    for tab in FilterTab::ALL {
        let active = state.filter_tab == tab;
        tabs = tabs.child(
            underline_filter_tab(tab, active, p).on_press(move |s: &mut AppState| s.set_filter_tab(tab)),
        );
    }
    let switcher = row()
        .key("table-layout-segmented")
        .w_fit()
        .items_center()
        .gap(2.0)
        .px(3.0)
        .py(3.0)
        .radius(8.0)
        .fill(p.input)
        .border(1.0, p.border)
        .child(layout_segment(
            "table-layout-three-pane", "三栏视图",
            state.settings.layout == DesktopLayout::ThreePane, m, p, DesktopLayout::ThreePane,
        ))
        .child(layout_segment(
            "table-layout-horizontal-table", "上下表格",
            state.settings.layout == DesktopLayout::HorizontalTable, m, p, DesktopLayout::HorizontalTable,
        ));
    col().w_full().child(
        row().w_full().px(m.table_px).py(m.table_bar_py).items_center()
            .justify_between().gap(8.0)
            .child(tabs)
            .child(switcher),
    ).child(divider(p))
}

fn layout_segment(
    key: &'static str,
    label: &'static str,
    active: bool,
    m: &Metrics,
    p: &ThemePalette,
    target: DesktopLayout,
) -> El {
    row()
        .key(key)
        .role("radio")
        .label(label)
        .checked(active)
        .w_fit()
        .px(m.table_seg_px)
        .py(m.table_seg_py)
        .radius(6.0)
        .fill(if active { p.selected } else { Color::TRANSPARENT })
        .border(1.0, if active { p.accent } else { Color::TRANSPARENT })
        .hover(p.hover)
        .press(p.selected)
        .on_press(move |s: &mut AppState| {
            if s.settings.layout != target {
                s.set_layout(target);
                s.queue_effect(UiEffect::SaveSettings);
            }
        })
        .child(
            text(label)
                .font(type_::LABEL)
                .color(if active { p.text_primary } else { p.text_secondary }),
        )
}

fn header_row(m: &Metrics, p: &ThemePalette) -> El {
    let cell = |label: &str| text(label.to_owned()).font(type_::LABEL).color(p.text_muted).truncate();
    row().key("table-header").w_full().h(m.table_header_h).px(m.table_px).gap(m.table_gap)
        .items_center().fill(p.input)
        .child(el().w(2.0))
        .child(el().w(COL_STAR))
        .child(el().w(COL_SENDER).child(cell("发件人")))
        .child(el().grow(1.0).min_w(0.0).child(cell("主题")))
        .child(el().key("table-header-attach").w(COL_ATTACH).child(cell("附件")))
        .child(el().w(COL_TIME).child(cell("时间")))
}

fn table_rows(
    messages: &[&MessageSummary],
    state: &AppState,
    m: &Metrics,
    p: &ThemePalette,
) -> El {
    let mut list = col().key("table-rows").grow(1.0).min_h(0.0).w_full()
        .scroll(ScrollSpec::default());
    if messages.is_empty() {
        return list.child(
            col().key("table-empty").w_full().py(48.0).items_center().gap(8.0)
                .child(icon(&icons::INBOX, 24.0).color(p.text_muted))
                .child(text("没有符合条件的邮件").font(type_::BODY).color(p.text_muted)),
        );
    }
    let mut children: Vec<El> = Vec::with_capacity(messages.len() * 2);
    for (index, message) in messages.iter().enumerate() {
        let selected = state.selected_message.as_ref()
            .is_some_and(|detail| detail.summary.id == message.id);
        children.push(table_row(message, selected, m, p));
        if index + 1 < messages.len() {
            children.push(divider(p));
        }
    }
    list = list.children(children);
    list
}

fn table_row(message: &MessageSummary, selected: bool, m: &Metrics, p: &ThemePalette) -> El {
    let unread = message.is_unread();
    let id = message.id.clone();
    let marker = if selected { p.accent } else { Color::TRANSPARENT };
    let star_cell = if message.is_starred {
        icon(&icons::STAR, 13.0).color(p.warning)
    } else {
        el().size(13.0, 13.0)
    };
    let attach_cell = if message.pgp.is_verified() {
        icon(&icons::SHIELD_CHECK, 13.0).color(p.success)
    } else if message.has_attachments {
        icon(&icons::PAPERCLIP, 13.0).color(p.text_muted)
    } else {
        el().size(13.0, 13.0)
    };
    let dot = if unread {
        el().key(format!("table-unread-dot-{}", message.id))
            .size(5.0, 5.0).shrink().radius(m.dot_radius).fill(p.unread_dot)
    } else {
        el().size(5.0, 5.0).shrink()
    };
    row().key(format!("table-row-{}", message.id)).role("button")
        .label(message.subject.clone()).w_full().px(m.table_px).py(m.table_row_py)
        .gap(m.table_gap).items_stretch()
        .fill(if selected { p.selected } else { Color::TRANSPARENT })
        .hover(p.hover).press(p.selected)
        .on_press(move |s: &mut AppState| s.queue_effect(UiEffect::SelectMessage(id.clone())))
        .child(el().key(format!("table-row-bar-{}", message.id)).w(2.0).fill(marker))
        .child(
            row().grow(1.0).min_w(0.0).items_center().gap(m.table_gap)
                .child(el().w(COL_STAR).child(star_cell))
                .child(
                    row().w(COL_SENDER).gap(5.0).items_center().shrink()
                        .child(dot)
                        .child(text(message.from.short_label().to_owned())
                            .font(if unread { type_::TITLE } else { type_::BODY })
                            .color(if unread { p.text_primary } else { p.text_secondary })
                            .grow(1.0).truncate()),
                )
                .child(
                    text(row_subject(message))
                        .font(if unread { type_::TITLE } else { type_::BODY })
                        .color(if unread { p.text_primary } else { p.text_secondary })
                        .grow(1.0).min_w(0.0).truncate(),
                )
                .child(el().w(COL_ATTACH).child(attach_cell))
                .child(el().w(COL_TIME)
                    .child(text(message.display_time.clone()).font(type_::LABEL).color(p.text_muted).truncate())),
        )
}

fn vim_status_bar(m: &Metrics, p: &ThemePalette) -> El {
    const HINTS: [(&str, &str); 6] = [
        ("j/k", "上下选择"),
        ("Enter", "打开"),
        ("r", "回复"),
        ("e", "归档"),
        ("#", "删除"),
        ("?", "帮助"),
    ];
    row()
        .key("table-vim-status-bar")
        .w_full()
        .items_center()
        .gap(12.0)
        .px(m.table_px)
        .py(if m.compact { 3.0 } else { 5.0 })
        .fill(p.sidebar)
        .child(text("Vim").font(type_::LABEL).color(p.accent))
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .items_center()
                .gap(14.0)
                .children(HINTS.into_iter().map(|(key, action)| {
                    row()
                        .shrink()
                        .items_center()
                        .gap(4.0)
                        .child(text(key).font(type_::LABEL).color(p.text_secondary))
                        .child(text(action).font(type_::LABEL).color(p.text_muted))
                })),
        )
}
