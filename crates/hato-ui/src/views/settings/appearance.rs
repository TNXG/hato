//! Settings -> Appearance pane: unified scheme/density/layout controls above live preview.

use rune::tok::type_;
use rune::{El, ScrollSpec, col, text};

use crate::components::{divider, tonal_pane};
use crate::model::AppState;
use crate::theme::ThemePalette;
use crate::views::appearance;

pub(super) fn appearance_pane(state: &AppState, p: &ThemePalette, mobile: bool) -> El {
    let pad_x = if mobile { 16.0 } else { 32.0 };
    let pad_y = if mobile { 18.0 } else { 24.0 };
    let header = col()
        .w_full()
        .gap(4.0)
        .child(text("外观与布局").font(type_::TITLE).color(p.text_primary))
        .child(
            text("配色、密度和桌面布局即时预览，修改自动保存。")
                .font(type_::BODY)
                .color(p.text_secondary)
                .wrap()
                .w_full(),
        );
    let content = col()
        .key("settings-appearance-content")
        .w_full()
        .max_w(760.0)
        .gap(if mobile { 14.0 } else { 16.0 })
        .px(pad_x)
        .py(pad_y)
        .child(header)
        .child(divider(p))
        .child(appearance::controls_with_layout(state, p, mobile))
        .child(appearance::preview(state, p, mobile));
    tonal_pane("settings-appearance-pane", p.reading, p)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .child(
            col()
                .key("settings-appearance-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .scroll(ScrollSpec::default())
                .child(content),
        )
}
