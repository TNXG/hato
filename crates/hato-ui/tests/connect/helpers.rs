use hato_ui::{AppState, view};
use rune::{Env, Runtime};

pub(crate) fn connect_state(can_cancel: bool) -> AppState {
    let mut state = AppState::default();
    state.open_onboarding(can_cancel);
    state
}

pub(crate) fn desktop_rt(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, (1280.0, 800.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

pub(crate) fn mobile_rt(state: AppState) -> Runtime<AppState> {
    let mut rt = Runtime::new(state, view, (390.0, 844.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

pub(crate) fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..25 {
        rt.frame(0.02);
    }
}

pub(crate) fn has_text(rt: &Runtime<AppState>, needle: &str) -> bool {
    rt.elements().into_iter().any(|element| {
        element.text.as_deref().is_some_and(|text| text.contains(needle))
            || element.label.as_deref().is_some_and(|label| label.contains(needle))
    })
}
