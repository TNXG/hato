//! Settings -> Accounts pane: real account list with sync, add, remove, and OAuth sync settings.

use hato_domain::{Account, OAuthSyncPreference};
use rune::tok::type_;
use rune::{El, ScrollSpec, TextStyle, col, icon, row, text};

use crate::components::{divider, tonal_pane};
use crate::model::{AppState, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons::{INBOX, PLUS, REFRESH, TRASH};

/// Accounts center pane for `SettingsSection::Accounts`.
pub(super) fn accounts_pane(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let pad_x = if mobile { 16.0 } else { 24.0 };
    let add = row()
        .key("settings-accounts-add")
        .role("button")
        .label("添加账号")
        .w_fit()
        .gap(5.0)
        .items_center()
        .px(10.0)
        .py(6.0)
        .radius(8.0)
        .fill(p.accent)
        .hover(p.accent.alpha(0.88))
        .press(p.accent.alpha(0.74))
        .on_press(|s: &mut AppState| s.open_onboarding(true))
        .child(icon(&PLUS, 14.0).color(p.accent_ink))
        .child(text("添加账号").font(type_::LABEL).color(p.accent_ink));
    let header = row()
        .key("settings-accounts-header")
        .w_full()
        .items_center()
        .justify_between()
        .px(pad_x)
        .py(16.0)
        .child(text("邮箱账号").font(type_::TITLE).color(p.text_primary))
        .child(add);
    let list = if state.accounts.is_empty() {
        col()
            .key("settings-accounts-empty")
            .w_full()
            .center()
            .gap(8.0)
            .px(16.0)
            .py(36.0)
            .radius(10.0)
            .fill(p.sidebar)
            .border(1.0, p.border)
            .child(icon(&INBOX, 24.0).color(p.text_muted))
            .child(text("尚未添加邮箱账号").font(type_::BODY).color(p.text_muted))
            .child(
                text("点击右上角“添加账号”连接你的邮箱")
                    .font(type_::LABEL)
                    .color(p.text_muted),
            )
    } else {
        col()
            .key("settings-accounts-list")
            .w_full()
            .gap(8.0)
            .children(state.accounts.iter().map(|account| account_row(account, p)))
    };
    let body = col()
        .key("settings-accounts-content")
        .w_full()
        .max_w(760.0)
        .gap(18.0)
        .px(pad_x)
        .py(if mobile { 16.0 } else { 20.0 })
        .child(list)
        .child(divider(p))
        .child(sync_preference_section(state, p, mobile));
    tonal_pane("settings-accounts-pane", p.reading, p)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .child(header)
        .child(divider(p))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .scroll(ScrollSpec::default())
                .child(body),
        )
}

fn sync_preference_section(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let current = state.settings.oauth_sync_preference;
    let mut choices = row()
        .key("settings-oauth-sync-preferences")
        .role("radiogroup")
        .label("OAuth 邮件同步")
        .padding(2.0)
        .gap(2.0)
        .radius(8.0)
        .fill(p.sidebar)
        .border(1.0, p.border);
    choices = if mobile {
        choices.w_full()
    } else {
        choices.w_fit().shrink()
    };
    for pref in OAuthSyncPreference::ALL {
        let active = current == pref;
        let key = match pref {
            OAuthSyncPreference::Auto => "settings-oauth-sync-auto",
            OAuthSyncPreference::Http => "settings-oauth-sync-http",
            OAuthSyncPreference::ImapSmtp => "settings-oauth-sync-imap",
        };
        let style = TextStyle::new(12.5, if active { 500.0 } else { 400.0 });
        let mut item = row()
            .key(key)
            .role("radio")
            .label(pref.label())
            .checked(active)
            .h(if mobile { 44.0 } else { 28.0 })
            .center()
            .px(if mobile { 8.0 } else { 11.0 })
            .radius(6.0)
            .fill(if active { p.reading } else { p.sidebar.alpha(0.0) })
            .border(1.0, if active { p.border } else { p.border.alpha(0.0) })
            .hover(if active { p.reading } else { p.hover })
            .press(p.selected)
            .press_scale(0.98)
            .on_press(move |s: &mut AppState| {
                if s.settings.oauth_sync_preference != pref {
                    s.settings.oauth_sync_preference = pref;
                    s.queue_effect(UiEffect::SaveSettings);
                }
            })
            .child(
                text(pref.label())
                    .font(style)
                    .color(if active { p.text_primary } else { p.text_secondary }),
            );
        item = if mobile { item.grow(1.0) } else { item.w_fit() };
        choices = choices.child(item);
    }

    let info = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(text("OAuth 邮件同步").font(type_::TITLE).color(p.text_primary))
        .child(
            text(
                "Gmail 优先按所选方式同步并自动回退；Outlook 按所选方式申请权限，切换后需重新授权。",
            )
            .font(type_::LABEL)
            .color(p.text_muted)
            .wrap(),
        );

    if mobile {
        col()
            .key("settings-oauth-sync-section")
            .w_full()
            .gap(10.0)
            .child(info)
            .child(choices)
    } else {
        row()
            .key("settings-oauth-sync-section")
            .w_full()
            .items_center()
            .justify_between()
            .gap(20.0)
            .child(info)
            .child(choices)
    }
}

fn account_row(account: &Account, p: &ThemePalette) -> El {
    let sync = row()
        .key(format!("settings-account-sync-{}", account.id))
        .role("button")
        .label("立即同步")
        .w_fit()
        .gap(5.0)
        .items_center()
        .px(10.0)
        .py(6.0)
        .radius(7.0)
        .fill(p.raised)
        .border(1.0, p.border)
        .hover(p.hover)
        .press(p.selected)
        .on_press({
            let id = account.id.clone();
            move |s: &mut AppState| s.queue_effect(UiEffect::SyncAccount(id.clone()))
        })
        .child(icon(&REFRESH, 13.0).color(p.text_secondary))
        .child(text("立即同步").font(type_::LABEL).color(p.text_primary));
    let remove = row()
        .key(format!("settings-account-remove-{}", account.id))
        .role("button")
        .label("移除账号")
        .w_fit()
        .gap(5.0)
        .items_center()
        .px(10.0)
        .py(6.0)
        .radius(7.0)
        .fill(p.raised)
        .border(1.0, p.danger.alpha(0.4))
        .hover(p.danger.alpha(0.12))
        .press(p.danger.alpha(0.22))
        .on_press({
            let id = account.id.clone();
            move |s: &mut AppState| s.queue_effect(UiEffect::RemoveAccount(id.clone()))
        })
        .child(icon(&TRASH, 13.0).color(p.danger))
        .child(text("移除账号").font(type_::LABEL).color(p.danger));
    row()
        .key(format!("settings-account-row-{}", account.id))
        .role("listitem")
        .label(account.email.clone())
        .w_full()
        .items_center()
        .gap(12.0)
        .px(10.0)
        .py(12.0)
        .radius(8.0)
        .fill(p.raised)
        .border(1.0, p.border)
        .child(icon(&INBOX, 18.0).color(p.accent))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(account.display_name.clone())
                        .font(type_::TITLE)
                        .color(p.text_primary)
                        .truncate(),
                )
                .child(
                    text(account.email.clone())
                        .font(type_::LABEL)
                        .color(p.text_muted)
                        .truncate(),
                ),
        )
        .child(sync)
        .child(remove)
}
