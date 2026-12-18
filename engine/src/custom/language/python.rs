//! What a Python custom rule may name: Ruff Python AST node kinds and fields, and the snippets a `pattern` holds.
use crate::python::tree::KINDS;
use ruff_python_ast::PythonVersion;
use std::sync::LazyLock;

pub fn kinds() -> impl Iterator<Item = &'static str> {
    KINDS.iter().map(|(kind, _)| *kind)
}

pub fn fields(kind: &str) -> Option<impl Iterator<Item = &'static str>> {
    KINDS.iter().find(|(known, _)| *known == kind).map(|(_, fields)| fields.iter().copied())
}

pub fn all_fields() -> impl Iterator<Item = &'static str> {
    KINDS.iter().flat_map(|(_, fields)| fields.iter().copied())
}

/// The identifier a metavariable is written as in the snippet the Python parser reads:
/// `$X` is `__np_one_X`, `$$$X` is `__np_many_X`.
pub const ONE: &str = "__np_one_";
pub const MANY: &str = "__np_many_";

pub fn spelled(snippet: &str) -> String {
    static META: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\$(\$\$)?([A-Z_][A-Z0-9_]*)").expect("meta regex"));
    META.replace_all(snippet, |found: &regex::Captures| {
        format!("{}{}", if found.get(1).is_some() { MANY } else { ONE }, &found[2])
    })
    .into_owned()
}

/// Places tried in order until the snippet parses cleanly as a Python module without syntax errors.
const PLACES: &[(&str, &str)] = &[
    ("", "\n"),
    ("def __np():\n    ", "\n"),
    ("class __Np:\n    ", "\n"),
    ("if True:\n    pass\n", "\n"),
    ("try:\n    pass\n", "\n"),
    ("match _:\n    ", "\n"),
];

/// Parses the snippet (with metavariables spelled as identifiers) inside the first wrapper where it parses
/// cleanly as valid Python, returning `(wrapped_text, snippet_start, snippet_end)`.
pub fn placed(snippet: &str) -> Result<(String, usize, usize), String> {
    let trimmed = spelled(snippet.trim());
    if trimmed.is_empty() {
        return Err("the pattern is empty".into());
    }
    for (before, after) in PLACES {
        let text = if before.ends_with("    ") && trimmed.contains('\n') {
            let indented = trimmed.replace('\n', "\n    ");
            format!("{before}{indented}{after}")
        } else {
            format!("{before}{trimmed}{after}")
        };
        let start = before.len();
        let end = text.len() - after.len();
        if crate::python::parse_source("pattern.py", text.clone(), PythonVersion::latest()).is_ok() {
            return Ok((text, start, end));
        }
    }
    Err("it is no Python expression, statement, function or class".into())
}

/// The kind of node a snippet stands for, none for a lone metavariable, or why it cannot be a pattern.
pub fn pattern(snippet: &str) -> Result<Option<String>, String> {
    let compiled = crate::custom::python::pattern::compile(snippet)?;
    Ok(compiled.kind().map(str::to_string))
}
