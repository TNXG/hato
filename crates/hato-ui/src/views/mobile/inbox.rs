//! Mobile (< 720 pt) unified inbox: bare header icons, editable search, underline filter tabs,
//! full-bleed native message list with swipe-to-archive trough, and floating compose action.

use hato_domain::{AccountId, Draft, FilterTab};
use rune::tok::type_;
use rune::{El, ScrollSpec, col, icon, row, text};
use rune_kit::TextInput;

use super::inbox_row;
use crate::components::{divider, mobile_bare_icon, underline_filter_tab};
use crate::model::AppState;
use crate::theme::ThemePalette;
use crate::theme::icons;
use crate::views::desktop::density::{Metrics, metrics};
use crate::views::selected_list_title;

/// Full mobile inbox surface for widths below the 720 pt breakpoint.
pub fn mobile_inbox_view(state: &AppState, p: &ThemePalette) -> El {
    let m = metrics(state);
    let messages = state.filtered_messages();
    let mut list = col()
        .key("mobile-inbox-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    if messages.is_empty() {
        let empty_label = if state.has_search_query() { "没有匹配的邮件" } else { "收件箱是空的" };
        list = list.child(
            col().w_full().items_center().gap(8.0).py(72.0)
                .child(icon(&icons::INBOX, 28.0).color(p.text_muted))
                .child(text(empty_label).font(type_::BODY).color(p.text_muted)),
        );
    } else {
        for message in messages {
            list = list.child(inbox_row::message_item(state, message, &m, p));
        }
    }
    col()
        .key("mobile-inbox")
        .w_full()
        .h_full()
        .fill(p.list)
        .min_h(0.0)
        .child(top_bar(state, &m, p))
        .child(search_row(state, &m, p))
        .child(filter_tabs(state, p))
        .child(list)
        .child(compose_fab(p))
}

fn top_bar(state: &AppState, m: &Metrics, p: &ThemePalette) -> El {
    let unread = state.unread_count();
    let label = format!("{unread} 封未读");
    row()
        .key("mobile-inbox-topbar")
        .w_full()
        .items_center()
        .gap(2.0)
        .px(8.0)
        .py(m.mobile_top_py)
        .fill(p.list)
        .child(
            mobile_bare_icon("mobile-menu", &icons::MENU, p)
                .on_press(|s: &mut AppState| s.open_mobile_drawer()),
        )
        .child(
            row().grow(1.0).min_w(0.0).items_center().justify_between().gap(8.0)
                .child(
                    text(selected_list_title(state).to_owned())
                        .font(type_::TITLE)
                        .color(p.text_primary)
                        .truncate(),
                )
                .child(
                    text(label.clone())
                        .key("mobile-unread-badge")
                        .label(label)
                        .font(type_::LABEL)
                        .color(p.accent),
                ),
        )
}

fn search_row(
    state: &AppState,
    m: &Metrics,
    p: &ThemePalette,
) -> El {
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
        .key("mobile-search")
        .w_full()
        .min_w(0.0);
    row().key("mobile-search-wrap").w_full().px(12.0).py(m.mobile_search_py).fill(p.list).child(input)
}

fn filter_tabs(state: &AppState, p: &ThemePalette) -> El {
    let mut tabs = row()
        .key("mobile-inbox-tabs")
        .w_full()
        .items_center()
        .gap(2.0)
        .px(8.0)
        .fill(p.list);
    for tab in FilterTab::ALL {
        let active = state.filter_tab == tab;
        tabs = tabs.child(
            underline_filter_tab(tab, active, p)
                .on_press(move |s: &mut AppState| s.set_filter_tab(tab)),
        );
    }
    col().w_full().child(tabs).child(divider(p))
}

fn compose_fab(p: &ThemePalette) -> El {
    row()
        .key("mobile-compose-fab")
        .role("button")
        .label("写邮件")
        .pin(None, None, Some(16.0), Some(24.0))
        .w_fit()
        .items_center()
        .gap(6.0)
        .px(16.0)
        .py(11.0)
        .radius(12.0)
        .fill(p.accent)
        .hover(p.accent.alpha(0.92))
        .press(p.accent.alpha(0.82))
        .shadow(4.0, 14.0, p.shadow)
        .child(icon(&icons::PLUS, 18.0).color(p.accent_ink))
        .child(text("写邮件").font(type_::TITLE).color(p.accent_ink))
        .on_press(|s: &mut AppState| {
            let account_id = s
                .accounts
                .first()
                .map(|account| account.id.clone())
                .or_else(|| s.messages.first().map(|message| message.account_id.clone()))
                .unwrap_or_else(|| AccountId::from("local"));
            let draft = Draft {
                id: format!("draft-new-{}", s.messages.len()),
                account_id,
                in_reply_to: None,
                to: Vec::new(),
                cc: Vec::new(),
                bcc: Vec::new(),
                subject: String::new(),
                body_markdown: String::new(),
                quoted_original: None,
                pgp_encrypt: false,
                pgp_sign: false,
                attachments: Vec::new(),
            };
            s.open_compose(draft);
        })
}
