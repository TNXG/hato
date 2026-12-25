#![forbid(unsafe_code)]
//! `hato` binary entry point: CLI handling, headless `.eml` import, and the
//! Rune application shell wired to a store-backed [`HatoController`].

mod cli;
mod controller;
mod controller_effects;
mod scenes;
mod sync_auth;
mod sync_worker;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{LazyLock, Mutex, OnceLock};

use cli::CliArgs;
use controller::HatoController;
use hato_ui::AppState;
use rune::AppSpec;

const WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);

/// Purple-blue Washi app icon shown in the taskbar / Dock / window.
pub(crate) const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/hato-icon-256.png");

static DB_PATH: OnceLock<PathBuf> = OnceLock::new();
static ACTIVE: LazyLock<Mutex<Option<HatoController>>> = LazyLock::new(|| Mutex::new(None));

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hato: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args = CliArgs::parse_env().map_err(|error| error.to_string())?;
    if let Some(dir) = &args.import_eml {
        return run_import(&args, dir);
    }
    let _ = DB_PATH.set(args.db.clone());
    if let Err(err) = rune::set_app_icon(APP_ICON_PNG) {
        eprintln!("hato: failed to set app icon: {err}");
    }
    rune::App::new(AppSpec::<AppState> {
        scenes: scenes::SCENES,
        poll: Some(poll),
        ..AppSpec::new("Hato", WINDOW_SIZE, init_state, hato_ui::view)
    })
    .titlebar(rune::Titlebar::new(40.0).controls(false).own_frame(true))
    .run();
    Ok(())
}

fn run_import(args: &CliArgs, dir: &std::path::Path) -> Result<(), String> {
    let mut controller = HatoController::open(&args.db).map_err(|error| error.to_string())?;
    let outcome = controller
        .import_eml(dir)
        .map_err(|error| error.to_string())?;
    println!(
        "imported {} message(s); rules scanned {} message(s), matched {}, {} hit(s)",
        outcome.imported,
        outcome.report.scanned,
        outcome.report.matched_messages,
        outcome.report.rule_hits
    );
    Ok(())
}

fn init_state() -> AppState {
    let path = DB_PATH
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from(cli::DEFAULT_DB));
    let controller = match HatoController::open(&path) {
        Ok(controller) => controller,
        Err(error) => {
            eprintln!("hato: failed to open database {}: {error}", path.display());
            return AppState::default();
        }
    };
    let state = match controller.hydrate() {
        Ok(state) => state,
        Err(error) => {
            eprintln!("hato: failed to load mailbox: {error}");
            AppState::default()
        }
    };
    *ACTIVE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(controller);
    state
}

fn poll(state: &mut AppState, _dt: f64, _tx: &mut rune::Tx) -> bool {
    let mut guard = ACTIVE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(controller) = guard.as_mut() else {
        return false;
    };
    let mut changed = false;
    match controller.poll_background(state) {
        Ok(updated) => changed |= updated,
        Err(error) => {
            state.status_notice = Some(error.to_string());
            changed = true;
        }
    }
    match controller.drain_effects(state) {
        Ok(count) => changed |= count > 0,
        Err(error) => {
            state.status_notice = Some(error.to_string());
            changed = true;
        }
    }
    changed
}
