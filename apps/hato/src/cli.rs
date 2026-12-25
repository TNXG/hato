#![forbid(unsafe_code)]
//! Command-line parsing for the `hato` binary.
//!
//! The app owns `--db` and `--import-eml`; every other argument (including
//! Rune's `--snap`, `--scene`, `--size`, `--tree`, ...) is preserved verbatim
//! and passed through to the Rune host.

use std::fmt;
use std::path::PathBuf;

/// Default database path used when `--db` is omitted.
pub const DEFAULT_DB: &str = "hato.db";

/// Parsed command-line options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliArgs {
    /// SQLite database path; `:memory:` selects a transient in-memory store.
    pub db: PathBuf,
    /// Directory of `.eml` files to import before launching the UI.
    pub import_eml: Option<PathBuf>,
    /// Arguments owned by Rune, kept in their original order.
    pub passthrough: Vec<String>,
}

impl Default for CliArgs {
    fn default() -> Self {
        Self {
            db: PathBuf::from(DEFAULT_DB),
            import_eml: None,
            passthrough: Vec::new(),
        }
    }
}

/// Errors raised while parsing Hato's own flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    /// A flag that requires an argument was given without one.
    MissingValue(&'static str),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingValue(flag) => write!(f, "missing value for {flag}"),
        }
    }
}

impl std::error::Error for CliError {}

impl CliArgs {
    /// Parse arguments without the program name.
    pub fn parse_from<I, S>(args: I) -> Result<Self, CliError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut parsed = Self::default();
        let mut iter = args.into_iter().map(Into::into);
        while let Some(arg) = iter.next() {
            if arg == "--db" {
                let value = iter.next().ok_or(CliError::MissingValue("--db"))?;
                parsed.db = PathBuf::from(value);
            } else if arg == "--import-eml" {
                let value = iter
                    .next()
                    .ok_or(CliError::MissingValue("--import-eml"))?;
                parsed.import_eml = Some(PathBuf::from(value));
            } else if let Some(value) = arg.strip_prefix("--db=") {
                parsed.db = PathBuf::from(value);
            } else if let Some(value) = arg.strip_prefix("--import-eml=") {
                parsed.import_eml = Some(PathBuf::from(value));
            } else {
                parsed.passthrough.push(arg);
            }
        }
        Ok(parsed)
    }

    /// Parse the process arguments (skipping `argv[0]`).
    pub fn parse_env() -> Result<Self, CliError> {
        Self::parse_from(std::env::args().skip(1))
    }

    /// `true` when the database is the transient in-memory store.
    #[allow(dead_code)]
    pub fn is_memory(&self) -> bool {
        self.db.as_os_str() == ":memory:"
    }

    /// Rune-owned arguments, preserved from the original command line.
    #[allow(dead_code)]
    pub fn rune_args(&self) -> Vec<String> {
        self.passthrough.clone()
    }
}
