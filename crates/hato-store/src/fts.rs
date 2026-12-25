//! Helpers that translate a user search string into an FTS5 or LIKE clause.
//!
//! The FTS5 table uses the `trigram` tokenizer so arbitrary substrings work
//! for both English and CJK text. Trigram indexes require at least three
//! characters, so shorter queries fall back to a parameterized `LIKE` scan.

/// How a non-empty search query should be executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchMode<'a> {
    /// No filtering requested.
    None,
    /// Full-text match via the FTS5 trigram index.
    Fts(&'a str),
    /// Short-query substring fallback.
    Like(&'a str),
}

/// Minimum query length (in characters) supported by the trigram tokenizer.
const TRIGRAM_MIN_CHARS: usize = 3;

pub(crate) fn classify(query: &str) -> SearchMode<'_> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        SearchMode::None
    } else if trimmed.chars().count() >= TRIGRAM_MIN_CHARS {
        SearchMode::Fts(trimmed)
    } else {
        SearchMode::Like(trimmed)
    }
}

/// Render an FTS5 MATCH expression matching `query` as a literal substring.
pub(crate) fn match_expression(query: &str) -> String {
    format!("\"{}\"", query.replace('"', "\"\""))
}

/// Wrap `query` in `%...%` and escape LIKE wildcards with a backslash.
pub(crate) fn like_pattern(query: &str) -> String {
    let mut pattern = String::with_capacity(query.len() + 2);
    pattern.push('%');
    for ch in query.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    pattern
}

/// Parameter count consumed by [`LIKE_CLAUSE`].
pub(crate) const LIKE_PARAM_COUNT: usize = 7;

/// Substring predicate over the user-visible and indexed message fields.
pub(crate) const LIKE_CLAUSE: &str = "(m.subject LIKE ? ESCAPE '\\' \
    OR m.snippet LIKE ? ESCAPE '\\' \
    OR m.body_text LIKE ? ESCAPE '\\' \
    OR m.from_address LIKE ? ESCAPE '\\' \
    OR m.from_name LIKE ? ESCAPE '\\' \
    OR m.to_json LIKE ? ESCAPE '\\' \
    OR m.cc_json LIKE ? ESCAPE '\\')";
