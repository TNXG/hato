#![allow(dead_code)]
#![forbid(unsafe_code)]

#[path = "../src/cli.rs"]
mod cli;

use cli::{CliArgs, CliError, DEFAULT_DB};
use std::path::PathBuf;

#[test]
fn defaults_use_local_database_and_no_import() {
    let args = CliArgs::parse_from(Vec::<String>::new()).expect("empty args");
    assert_eq!(args.db, PathBuf::from(DEFAULT_DB));
    assert_eq!(args.import_eml, None);
    assert!(args.passthrough.is_empty());
    assert!(!args.is_memory());
    assert!(args.rune_args().is_empty());
}

#[test]
fn consumes_hato_flags_and_preserves_rune_flags_in_order() {
    let args = CliArgs::parse_from([
        "--snap",
        "out.png",
        "--db",
        "/tmp/hato-test.db",
        "--scene",
        "desktop-light",
        "--import-eml",
        "/tmp/eml",
        "--size",
        "390x844",
        "--tree",
        "out.json",
    ]);
    let args = args.expect("valid args");
    assert_eq!(args.db, PathBuf::from("/tmp/hato-test.db"));
    assert_eq!(args.import_eml, Some(PathBuf::from("/tmp/eml")));
    assert_eq!(
        args.passthrough,
        vec![
            "--snap", "out.png", "--scene", "desktop-light", "--size", "390x844", "--tree",
            "out.json",
        ]
    );
    assert_eq!(
        args.rune_args(),
        vec![
            "--snap", "out.png", "--scene", "desktop-light", "--size", "390x844", "--tree",
            "out.json",
        ]
    );
}

#[test]
fn supports_equals_syntax_and_memory_database() {
    let args = CliArgs::parse_from(["--db=:memory:", "--import-eml=/tmp/in"]).expect("args");
    assert!(args.is_memory());
    assert_eq!(args.db, PathBuf::from(":memory:"));
    assert_eq!(args.import_eml, Some(PathBuf::from("/tmp/in")));
}

#[test]
fn repeated_flags_last_value_wins() {
    let args = CliArgs::parse_from(["--db", "first.db", "--db", "second.db"]).expect("args");
    assert_eq!(args.db, PathBuf::from("second.db"));
    assert!(args.passthrough.is_empty());
}

#[test]
fn missing_value_is_reported_for_hato_flags() {
    assert_eq!(
        CliArgs::parse_from(["--db"]).unwrap_err(),
        CliError::MissingValue("--db")
    );
    assert_eq!(
        CliArgs::parse_from(["--import-eml"]).unwrap_err(),
        CliError::MissingValue("--import-eml")
    );
    assert_eq!(
        CliError::MissingValue("--db").to_string(),
        "missing value for --db"
    );
}
