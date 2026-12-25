#![allow(dead_code)]
#![forbid(unsafe_code)]

#[path = "../src/controller.rs"]
mod controller;
#[path = "../src/controller_effects.rs"]
mod controller_effects;
#[path = "../src/scenes.rs"]
mod scenes;
#[path = "../src/sync_auth.rs"]
mod sync_auth;
#[path = "../src/sync_worker.rs"]
mod sync_worker;

use hato_ui::{AppState, view};
use rune::{Env, Runtime};

#[test]
fn every_scene_renders_the_root_surface() {
    for (name, apply) in scenes::SCENES {
        let mut state = AppState::default();
        apply(&mut state);
        let mobile = name.contains("mobile");
        let size = if mobile { (390.0, 844.0) } else { (1280.0, 800.0) };
        let mut runtime = Runtime::new(state, view, size, Env::new(mobile, 1.0));
        runtime.frame(0.0);
        let root = runtime.presented("hato-root").unwrap_or_else(|| panic!("{name} root"));
        assert!(root.0[2] > 100.0, "{name} root width");
        assert!(root.0[3] > 100.0, "{name} root height");
    }
}
