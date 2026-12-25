//! Settings center: desktop tonal nav + pane, mobile header + section tabs + pane.
//!
//! Appearance lives in [`appearance`], accounts in [`accounts`], filter rules in [`rules_list`]
//! and [`editor`]. The desktop sidebar only navigates sections; appearance controls live in the
//! appearance pane and are never duplicated in the nav.

mod accounts;
mod appearance;
mod editor;

use hato_domain::{
    ConditionField, ConditionOp, FilterAction, FilterCondition, FilterRule, MatchMode, RuleId,
};
use rune::tok::type_;
use rune::{El, ScrollSpec, col, el, icon, row, text};

use crate::components::{divider, tonal_pane};
use crate::model::{AppState, Route, SettingsSection};
use crate::theme::ThemePalette;
use crate::theme::icons::{ARROW_LEFT, PLUS};

/// Full settings center; `mobile` selects the single-column layout with section tabs.
pub fn settings_view(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let section = match &state.active_route {
        Route::Settings(section) => *section,
        _ => SettingsSection::FilterRules,
    };
    if mobile {
        return mobile_settings(state, section, p);
    }
    let root = row().key("settings-root").w_full().h_full().fill(p.sidebar)
        .child(settings_nav(section, p));
    match section {
        SettingsSection::Appearance => root.child(appearance::appearance_pane(state, p, false)),
        SettingsSection::Accounts => root.child(accounts::accounts_pane(state, p, false)),
        SettingsSection::FilterRules => root
            .child(rules_list(state, p, false))
            .child(editor::rule_editor_pane(state, p)),
    }
}

fn mobile_settings(state: &AppState, section: SettingsSection, p: &ThemePalette) -> El {
    let body = match section {
        SettingsSection::Appearance => appearance::appearance_pane(state, p, true),
        SettingsSection::Accounts => accounts::accounts_pane(state, p, true),
        SettingsSection::FilterRules => col().key("settings-mobile-rules").w_full()
            .grow(1.0).min_h(0.0)
            .child(rules_list(state, p, true))
            .child(editor::rule_editor_pane(state, p)),
    };
    col().key("settings-root").w_full().h_full().min_h(0.0).fill(p.sidebar)
        .child(mobile_header(p))
        .child(mobile_tabs(section, p))
        .child(divider(p))
        .child(body)
}

fn mobile_header(p: &ThemePalette) -> El {
    row().key("settings-mobile-header").w_full().shrink().items_center().gap(8.0)
        .px(12.0).pt(12.0).pb(8.0)
        .child(back_button(p, true))
        .child(el().grow(1.0))
        .child(text("设置").font(type_::TITLE).color(p.text_primary))
}

fn back_button(p: &ThemePalette, mobile: bool) -> El {
    let base = row().key("settings-back").role("button").label("返回收件箱")
        .items_center().gap(5.0).px(8.0).radius(8.0)
        .hover(p.hover).press(p.selected)
        .on_press(|s: &mut AppState| s.open_mail())
        .child(icon(&ARROW_LEFT, 16.0).color(p.text_secondary));
    if mobile {
        base.w_fit().h(44.0)
            .child(text("收件箱").font(type_::LABEL).color(p.text_secondary))
    } else {
        base.w_full().gap(8.0).px(10.0).py(8.0)
            .child(text("返回收件箱").font(type_::LABEL).color(p.text_secondary))
    }
}

fn mobile_tabs(section: SettingsSection, p: &ThemePalette) -> El {
    let tabs = [
        (SettingsSection::Accounts, "settings-nav-accounts", "邮箱账号"),
        (SettingsSection::FilterRules, "settings-nav-rules", "过滤规则"),
        (SettingsSection::Appearance, "settings-nav-appearance", "外观与布局"),
    ];
    row().key("settings-mobile-tabs").w_full().shrink().gap(6.0).px(12.0).pb(10.0)
        .children(tabs.into_iter().map(|(target, key, label)| {
            let active = section == target;
            row().key(key).role("tab").label(label).checked(active)
                .grow(1.0).h(44.0).center().radius(8.0)
                .fill(if active { p.selected } else { p.raised })
                .border(1.0, if active { p.accent } else { p.border })
                .hover(p.hover).press(p.selected)
                .on_press(move |s: &mut AppState| s.open_settings(target))
                .child(text(label).font(type_::LABEL)
                    .color(if active { p.text_primary } else { p.text_secondary }))
        }))
}

fn settings_nav(section: SettingsSection, p: &ThemePalette) -> El {
    let body = col().key("settings-nav-body").w_full().h_full().gap(2.0).px(10.0).py(12.0)
        .child(back_button(p, false))
        .child(text("设置").font(type_::LABEL).color(p.text_muted)
            .w_full().px(10.0).pt(14.0).pb(6.0))
        .child(nav_row("settings-nav-accounts", "邮箱账号", section == SettingsSection::Accounts, p)
            .on_press(|s: &mut AppState| s.open_settings(SettingsSection::Accounts)))
        .child(nav_row("settings-nav-rules", "过滤规则", section == SettingsSection::FilterRules, p)
            .on_press(|s: &mut AppState| s.open_settings(SettingsSection::FilterRules)))
        .child(nav_row("settings-nav-appearance", "外观与布局", section == SettingsSection::Appearance, p)
            .on_press(|s: &mut AppState| s.open_settings(SettingsSection::Appearance)));
    tonal_pane("settings-nav", p.sidebar, p).w(224.0).h_full().shrink().child(body)
}

pub(super) fn choice_button(key: &'static str, label: &'static str, active: bool, p: &ThemePalette) -> El {
    let fill = if active { p.selected } else { p.raised };
    let border = if active { p.accent } else { p.border };
    let ink = if active { p.text_primary } else { p.text_secondary };
    row().key(key).role("radio").label(label).checked(active)
        .grow(1.0).h(30.0).center().radius(7.0).fill(fill).border(1.0, border)
        .hover(p.hover).press(p.selected)
        .child(text(label).font(type_::LABEL).color(ink))
}

fn nav_row(key: &'static str, label: &'static str, active: bool, p: &ThemePalette) -> El {
    let dot = if active { p.accent } else { p.sidebar };
    let ink = if active { p.text_primary } else { p.text_secondary };
    let base = row().key(key).role("button").label(label).checked(active).w_full()
        .gap(8.0).items_center().px(10.0).py(9.0).radius(8.0)
        .hover(p.hover).press(p.selected)
        .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
        .child(text(label).font(type_::LABEL).color(ink));
    if active { base.fill(p.selected) } else { base }
}

fn rules_list(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let new_btn = row().key("settings-rules-new").role("button").label("新建规则")
        .w_fit().gap(5.0).items_center().px(9.0).py(6.0).radius(8.0)
        .fill(p.raised).border(1.0, p.border).hover(p.hover).press(p.selected)
        .child(icon(&PLUS, 14.0).color(p.text_secondary))
        .child(text("新建").font(type_::LABEL).color(p.text_primary))
        .on_press(new_rule);
    let body = if state.rules.is_empty() {
        col().key("settings-rules-empty").w_full().px(16.0).py(18.0)
            .child(text("暂无过滤规则").font(type_::BODY).color(p.text_secondary))
    } else {
        col().key("settings-rules-rows").w_full().gap(2.0).px(8.0).py(8.0)
            .children(state.rules.iter().map(|rule| rule_row(state, rule, p)))
    };
    let pane = tonal_pane("settings-rules-list", p.list, p)
        .child(row().key("settings-rules-header").w_full().items_center().justify_between()
            .px(16.0).py(if mobile { 10.0 } else { 14.0 })
            .child(text("过滤规则").font(type_::TITLE).color(p.text_primary))
            .child(new_btn))
        .child(divider(p))
        .child(col().key("settings-rules-scroll").w_full().grow(1.0).min_h(0.0)
            .scroll(ScrollSpec::default()).child(body));
    if mobile { pane.w_full().h(190.0).shrink() } else { pane.w(286.0).h_full().shrink() }
}

fn new_rule(state: &mut AppState) {
    let mut index = state.rules.len() + 1;
    let id = loop {
        let candidate = RuleId(format!("rule-local-{index}"));
        if !state.rules.iter().any(|rule| rule.id == candidate) {
            break candidate;
        }
        index += 1;
    };
    let rule = FilterRule {
        id: id.clone(), name: format!("新规则 {index}"), enabled: true,
        account_scope: None, match_mode: MatchMode::All,
        conditions: vec![FilterCondition {
            field: ConditionField::From, op: ConditionOp::Contains,
            value: "newsletter".to_owned(),
        }],
        actions: vec![FilterAction::MarkRead],
        apply_on_receive: true, apply_on_sent: false, hit_count: 0,
    };
    state.rules.push(rule);
    state.select_rule(id);
}

fn rule_row(state: &AppState, rule: &FilterRule, p: &ThemePalette) -> El {
    let selected = state.selected_rule_id.as_ref() == Some(&rule.id);
    let row_id = rule.id.clone();
    let toggle_id = rule.id.clone();
    let text_col = col().key(format!("rule-text-{}", rule.id)).grow(1.0).min_w(0.0).gap(2.0)
        .child(text(rule.name.clone()).font(type_::BODY).color(p.text_primary).truncate())
        .child(text(format!("命中 {} 次", rule.hit_count)).font(type_::LABEL).color(p.text_muted));
    let base = row().key(format!("rule-row-{}", rule.id)).role("button")
        .label(rule.name.clone()).checked(selected).w_full().gap(10.0)
        .items_center().px(10.0).py(9.0).radius(8.0).hover(p.hover).press(p.selected)
        .child(switch_visual(format!("rule-switch-{}", rule.id), rule.enabled, p)
            .on_press(move |s: &mut AppState| { s.toggle_rule_enabled(&toggle_id); }))
        .child(text_col);
    let base = if selected { base.fill(p.selected) } else { base };
    base.on_press(move |s: &mut AppState| s.select_rule(row_id.clone()))
}

/// Track + knob switch visual shared by rule list and editor timing rows.
pub(super) fn switch_visual(key: impl Into<String>, on: bool, p: &ThemePalette) -> El {
    let track = if on { p.accent } else { p.border_strong };
    let knob = el().size(12.0, 12.0).radius(6.0).fill(if on { p.accent_ink } else { p.raised });
    let spacer = el().size(2.0, 2.0);
    let children = if on { vec![knob, spacer] } else { vec![spacer, knob] };
    row().key(key.into()).role("switch").checked(on).w(34.0).h(18.0)
        .items_center().justify_between().px(3.0).radius(9.0).fill(track)
        .hover(p.hover).press(p.selected).children(children)
}

pub(super) fn field_text(field: ConditionField) -> &'static str {
    match field {
        ConditionField::From => "发件人",
        ConditionField::To => "收件人",
        ConditionField::Subject => "主题",
        ConditionField::HeaderListId => "邮件头",
        ConditionField::Body => "正文",
        ConditionField::HasAttachment => "含附件",
    }
}

pub(super) fn op_text(op: ConditionOp) -> &'static str {
    match op {
        ConditionOp::Contains => "包含",
        ConditionOp::Equals => "等于",
        ConditionOp::StartsWith => "开头是",
        ConditionOp::EndsWith => "结尾是",
        ConditionOp::IsTrue => "为真",
    }
}

pub(super) fn action_text(action: &FilterAction) -> String {
    match action {
        FilterAction::AddTag(tag) => format!("添加标签 {tag}"),
        FilterAction::MoveToFolder(folder) => format!("移动到文件夹 {folder}"),
        FilterAction::MarkRead => "标记为已读".to_owned(),
        FilterAction::Star => "加星标".to_owned(),
        FilterAction::StopProcessing => "停止后续规则".to_owned(),
    }
}
