//! Z2 elevated flat rule editor for the selected local filter rule.
//!
//! Hairline-separated sections (no nested cards): rule name, match mode and conditions,
//! actions, execution timing, action footer, and a local-storage notice.

use hato_domain::{ConditionField, ConditionOp, FilterAction, FilterCondition, FilterRule, MatchMode, RuleId};
use rune::tok::type_;
use rune::{El, ScrollSpec, col, el, icon, row, text};
use rune_kit::TextInput;
use super::{action_text, choice_button, field_text, op_text, switch_visual};
use crate::components::{divider, tonal_pane};
use crate::model::{AppState, UiEffect};
use crate::theme::ThemePalette;
use crate::theme::icons::{CHECK, FILTER, HARD_DRIVE, PLUS, REFRESH, TRASH, X};

/// Editor pane for `state.selected_rule_id` (falling back to the first rule).
pub(super) fn rule_editor_pane(state: &AppState, p: &ThemePalette) -> El {
    let pane = tonal_pane("settings-editor", p.reading, p).grow(1.0).h_full().min_w(0.0);
    let Some(rule) = selected_rule(state) else {
        return pane.child(empty_editor(p));
    };
    let id = rule.id.clone();
    let body = col().key("settings-editor-body").w_full().gap(0.0).px(32.0).py(24.0)
        .child(rule_name_section(state, rule, p))
        .child(divider(p))
        .child(match_mode_section(rule, &id, p))
        .child(divider(p))
        .child(conditions_section(state, rule, &id, p))
        .child(divider(p))
        .child(actions_section(rule, &id, p))
        .child(divider(p))
        .child(timing_section(rule, &id, p))
        .child(divider(p))
        .child(footer_actions(&id, p))
        .child(divider(p))
        .child(storage_footer(rule, p));
    pane.scroll(ScrollSpec::default()).child(body)
}

fn selected_rule(state: &AppState) -> Option<&FilterRule> {
    state.selected_rule_id.as_ref()
        .and_then(|id| state.rules.iter().find(|rule| &rule.id == id))
        .or_else(|| state.rules.first())
}

fn empty_editor(p: &ThemePalette) -> El {
    col().key("settings-editor-empty").w_full().grow(1.0).center().gap(8.0)
        .child(icon(&FILTER, 28.0).color(p.text_muted))
        .child(text("尚未选择过滤规则").font(type_::TITLE).color(p.text_secondary))
        .child(text("在左侧列表选择一条规则，或点击新建开始配置").font(type_::BODY).color(p.text_muted))
}

fn section(key: &'static str, label: &str, p: &ThemePalette) -> El {
    col().key(key).w_full().gap(10.0).py(18.0)
        .child(text(label.to_owned()).font(type_::LABEL).color(p.text_muted))
}

fn rule_name_section(state: &AppState, rule: &FilterRule, p: &ThemePalette) -> El {
    let status = if rule.enabled { "已启用" } else { "已暂停" };
    let status_ink = if rule.enabled { p.success } else { p.text_muted };
    let status_fill = if rule.enabled { p.success.alpha(0.14) } else { p.badge_bg };
    let kit = crate::theme::kit(state.settings.theme);
    let input = TextInput::new(&state.rule_name_input).placeholder("规则名称").label("规则名称")
        .width(None).clear_button().on_edit(|s: &mut AppState| &mut s.rule_name_input)
        .on_change(|s: &mut AppState, _| s.sync_rule_name_from_input())
        .build(&kit).key("rule-name-input").grow(1.0).min_w(0.0);
    section("settings-section-name", "规则名称", p).child(
        row().w_full().gap(10.0).items_center()
            .child(input)
            .child(
                el().w_fit().px(8.0).py(2.0).radius(6.0).fill(status_fill)
                    .child(text(status).font(type_::LABEL).color(status_ink)),
            ),
    )
}

fn match_mode_section(rule: &FilterRule, id: &RuleId, p: &ThemePalette) -> El {
    let all_id = id.clone();
    let any_id = id.clone();
    let all_active = rule.match_mode == MatchMode::All;
    section("settings-section-match", "条件关系", p).child(
        row().key("rule-match-mode").w_full().gap(8.0)
            .child(
                choice_button("rule-match-all", "满足全部条件", all_active, p)
                    .on_press(move |s: &mut AppState| {
                        update_rule(s, &all_id, |r| r.match_mode = MatchMode::All);
                    }),
            )
            .child(
                choice_button("rule-match-any", "满足任意一条", !all_active, p)
                    .on_press(move |s: &mut AppState| {
                        update_rule(s, &any_id, |r| r.match_mode = MatchMode::Any);
                    }),
            ),
    )
}

fn conditions_section(state: &AppState, rule: &FilterRule, id: &RuleId, p: &ThemePalette) -> El {
    let add_id = id.clone();
    let kit = crate::theme::kit(state.settings.theme);
    let rows = rule.conditions.iter().enumerate().map(|(index, cond)| {
        let remove_id = id.clone();
        let mut summary = row().grow(1.0).min_w(0.0).gap(8.0).items_center()
            .child(text(field_text(cond.field).to_owned()).font(type_::LABEL).color(p.text_primary))
            .child(text(op_text(cond.op).to_owned()).font(type_::LABEL).color(p.text_secondary));
        if index == 0 && cond.op != ConditionOp::IsTrue {
            let input = TextInput::new(&state.rule_value_input).placeholder("匹配值").label("匹配值")
                .width(None).on_edit(|s: &mut AppState| &mut s.rule_value_input)
                .on_change(|s: &mut AppState, _| s.sync_rule_value_from_input())
                .build(&kit).key("rule-value-input").grow(1.0).min_w(0.0);
            summary = summary.child(input);
        } else {
            let value = if cond.op == ConditionOp::IsTrue { "是".to_owned() } else { cond.value.clone() };
            summary = summary.child(text(value).font(type_::BODY).color(p.text_primary));
        }
        row().key(format!("rule-condition-{index}")).role("group")
            .label(format!("{} {} {}", field_text(cond.field), op_text(cond.op), cond.value))
            .w_full().gap(8.0).items_center().px(10.0).py(8.0).radius(8.0)
            .fill(p.input).border(1.0, p.border)
            .child(summary)
            .child(
                remove_button(format!("rule-condition-remove-{index}"), p).on_press(
                    move |s: &mut AppState| {
                        update_rule(s, &remove_id, |r| {
                            if r.conditions.len() > 1 {
                                r.conditions.remove(index);
                            }
                        });
                    },
                ),
            )
    });
    let add_btn = row().key("rule-add-condition").role("button").label("添加条件")
        .w_fit().gap(4.0).items_center().px(8.0).py(4.0).radius(6.0)
        .hover(p.hover).press(p.selected)
        .child(icon(&PLUS, 13.0).color(p.text_secondary))
        .child(text("添加条件").font(type_::LABEL).color(p.text_secondary))
        .on_press(move |s: &mut AppState| {
            update_rule(s, &add_id, |r| {
                r.conditions.push(FilterCondition {
                    field: ConditionField::Subject,
                    op: ConditionOp::Contains,
                    value: "关键词".to_owned(),
                });
            });
        });
    let head = row().w_full().items_center().justify_between()
        .child(text("匹配条件").font(type_::LABEL).color(p.text_muted))
        .child(add_btn);
    col().key("settings-section-conditions").w_full().gap(10.0).py(18.0)
        .child(head).children(rows)
}

fn actions_section(rule: &FilterRule, id: &RuleId, p: &ThemePalette) -> El {
    let rows = rule.actions.iter().enumerate().map(|(index, action)| {
        let remove_id = id.clone();
        row().key(format!("rule-action-{index}")).role("group").label(action_text(action))
            .w_full().gap(8.0).items_center().px(10.0).py(8.0).radius(8.0)
            .fill(p.input).border(1.0, p.border)
            .child(
                text(action_text(action)).font(type_::BODY).color(p.text_primary)
                    .grow(1.0).min_w(0.0),
            )
            .child(
                remove_button(format!("rule-action-remove-{index}"), p).on_press(
                    move |s: &mut AppState| {
                        update_rule(s, &remove_id, |r| {
                            if r.actions.len() > 1 {
                                r.actions.remove(index);
                            }
                        });
                    },
                ),
            )
    });
    let mark_id = id.clone();
    let star_id = id.clone();
    let stop_id = id.clone();
    let add_btn = |key: &'static str, label: &'static str, p: &ThemePalette| {
        row().key(key).role("button").label(label).w_fit().gap(4.0).items_center()
            .px(8.0).py(4.0).radius(6.0).fill(p.raised).border(1.0, p.border)
            .hover(p.hover).press(p.selected)
            .child(text(label).font(type_::LABEL).color(p.text_secondary))
    };
    let adders = row().key("rule-add-actions").w_full().gap(8.0)
        .child(add_btn("rule-add-mark-read", "标记已读", p).on_press(move |s: &mut AppState| {
            update_rule(s, &mark_id, |r| push_action(r, FilterAction::MarkRead));
        }))
        .child(add_btn("rule-add-star", "加星标", p).on_press(move |s: &mut AppState| {
            update_rule(s, &star_id, |r| push_action(r, FilterAction::Star));
        }))
        .child(add_btn("rule-add-stop", "停止处理", p).on_press(move |s: &mut AppState| {
            update_rule(s, &stop_id, |r| push_action(r, FilterAction::StopProcessing));
        }));
    section("settings-section-actions", "执行动作", p).children(rows).child(adders)
}

fn timing_section(rule: &FilterRule, id: &RuleId, p: &ThemePalette) -> El {
    let recv_id = id.clone();
    let sent_id = id.clone();
    let recv = timing_row("rule-timing-receive", "收到新邮件时", "新邮件到达本地收件箱后自动匹配", p)
        .child(
            switch_visual("rule-timing-receive-switch", rule.apply_on_receive, p)
                .on_press(move |s: &mut AppState| {
                    update_rule(s, &recv_id, |r| r.apply_on_receive = !r.apply_on_receive);
                }),
        );
    let sent = timing_row("rule-timing-sent", "发送邮件时", "发送本地邮件时同步匹配", p)
        .child(
            switch_visual("rule-timing-sent-switch", rule.apply_on_sent, p)
                .on_press(move |s: &mut AppState| {
                    update_rule(s, &sent_id, |r| r.apply_on_sent = !r.apply_on_sent);
                }),
        );
    section("settings-section-timing", "执行时机", p).child(recv).child(sent)
}

fn timing_row(key: &'static str, title: &str, hint: &str, p: &ThemePalette) -> El {
    row().key(key).w_full().gap(10.0).items_center().justify_between()
        .child(
            col().grow(1.0).min_w(0.0).gap(2.0)
                .child(text(title.to_owned()).font(type_::BODY).color(p.text_primary))
                .child(text(hint.to_owned()).font(type_::LABEL).color(p.text_muted)),
        )
}

fn footer_actions(id: &RuleId, p: &ThemePalette) -> El {
    let delete_id = id.clone();
    let save_id = id.clone();
    let run = row().key("rule-run-now").role("button").label("立即执行")
        .w_fit().gap(6.0).items_center().px(12.0).py(8.0).radius(8.0)
        .fill(p.raised).border(1.0, p.border).hover(p.hover).press(p.selected)
        .child(icon(&REFRESH, 14.0).color(p.text_secondary))
        .child(text("立即执行").font(type_::LABEL).color(p.text_primary))
        .on_press(|s: &mut AppState| s.queue_effect(UiEffect::RunRulesNow));
    let delete = row().key("rule-delete").role("button").label("删除规则")
        .w_fit().gap(6.0).items_center().px(12.0).py(8.0).radius(8.0)
        .fill(p.raised).border(1.0, p.danger.alpha(0.4))
        .hover(p.danger.alpha(0.12)).press(p.danger.alpha(0.22))
        .child(icon(&TRASH, 14.0).color(p.danger))
        .child(text("删除").font(type_::LABEL).color(p.danger))
        .on_press(move |s: &mut AppState| {
            let id = delete_id.clone();
            s.rules.retain(|r| r.id != id);
            if s.selected_rule_id.as_ref() == Some(&id) {
                s.selected_rule_id = s.rules.first().map(|r| r.id.clone());
            }
            s.queue_effect(UiEffect::DeleteRule(id));
        });
    let save = row().key("rule-save").role("button").label("保存规则")
        .w_fit().gap(6.0).items_center().px(14.0).py(8.0).radius(8.0)
        .fill(p.accent).border(1.0, p.accent).hover(p.accent).press(p.accent)
        .child(icon(&CHECK, 14.0).color(p.accent_ink))
        .child(text("保存").font(type_::LABEL).color(p.accent_ink))
        .on_press(move |s: &mut AppState| {
            let updated = s.rules.iter().find(|r| r.id == save_id).cloned();
            if let Some(rule) = updated {
                s.queue_effect(UiEffect::SaveRule(rule));
            }
        });
    row().key("rule-footer-actions").w_full().gap(10.0).items_center()
        .child(run).child(el().grow(1.0).min_w(0.0)).child(delete).child(save)
}

fn storage_footer(rule: &FilterRule, p: &ThemePalette) -> El {
    row().key("settings-editor-storage-footer").w_full().gap(8.0).items_center().py(12.0)
        .child(icon(&HARD_DRIVE, 15.0).color(p.text_muted))
        .child(
            text(format!("规则“{}”仅保存在本机，不会同步到邮件服务器", rule.name))
                .font(type_::LABEL).color(p.text_muted),
        )
}

fn remove_button(key: String, p: &ThemePalette) -> El {
    el().key(key).role("button").label("移除").size(24.0, 24.0).center().radius(6.0)
        .hover(p.hover).press(p.selected)
        .child(icon(&X, 13.0).color(p.text_muted))
}

fn update_rule(state: &mut AppState, id: &RuleId, edit: impl FnOnce(&mut FilterRule)) {
    if let Some(rule) = state.rules.iter_mut().find(|r| &r.id == id) {
        edit(rule);
    }
}

fn push_action(rule: &mut FilterRule, action: FilterAction) {
    if !rule.actions.contains(&action) {
        rule.actions.push(action);
    }
}
