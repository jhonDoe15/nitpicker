//! What a Rust rule may name: tree-sitter-rust's node kinds and fields, and the snippets a `pattern` holds.
use std::sync::LazyLock;

/// Each named node kind of the grammar with the fields it has.
static KINDS: LazyLock<Vec<(String, Vec<String>)>> = LazyLock::new(|| {
    let types: serde_json::Value = serde_json::from_str(tree_sitter_rust::NODE_TYPES).expect("node types");
    let mut found = Vec::new();
    for entry in types.as_array().into_iter().flatten() {
        let (Some(kind), Some(true)) = (entry["type"].as_str(), entry["named"].as_bool()) else {
            continue;
        };
        if kind.starts_with('_') {
            continue;
        }
        let fields = entry["fields"]
            .as_object()
            .map(|fields| fields.keys().cloned().collect())
            .unwrap_or_default();
        found.push((kind.to_string(), fields));
    }
    found
});

pub fn kinds() -> impl Iterator<Item = &'static str> {
    KINDS.iter().map(|(kind, _)| kind.as_str())
}

pub fn fields(kind: &str) -> Option<impl Iterator<Item = &'static str>> {
    KINDS
        .iter()
        .find(|(known, _)| known == kind)
        .map(|(_, fields)| fields.iter().map(String::as_str))
}

pub fn all_fields() -> impl Iterator<Item = &'static str> {
    KINDS.iter().flat_map(|(_, fields)| fields.iter().map(String::as_str))
}

/// The identifier a metavariable is written as in the snippet the grammar reads: `$X` is `__np_one_X`, `$$$X` is
/// `__np_many_X`.
pub const ONE: &str = "__np_one_";
pub const MANY: &str = "__np_many_";

pub fn spelled(snippet: &str) -> String {
    static META: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\$(\$\$)?([A-Z_][A-Z0-9_]*)").expect("regex"));
    META.replace_all(snippet, |found: &regex::Captures| {
        format!("{}{}", if found.get(1).is_some() { MANY } else { ONE }, &found[2])
    })
    .into_owned()
}

const PLACES: &[(&str, &str)] = &[
    ("fn __np() {\n", "\n}"),
    ("fn __np() {\n", ";\n}"),
    ("impl __Np {\n", "\n}"),
    ("", ""),
    ("type __Np = ", ";"),
    ("fn __np() { match __np {\n", "\n} }"),
];

/// The snippet, metavariables spelled for the grammar, inside the first place it reads as one whole node: the
/// whole text and where the snippet starts and ends in it.
pub fn placed(snippet: &str) -> Result<(String, usize, usize), String> {
    let spelled = spelled(snippet.trim());
    if spelled.is_empty() {
        return Err("the pattern is empty".into());
    }
    let fits = |trimmed: &str, (before, after): &(&str, &str)| {
        let text = format!("{before}{trimmed}{after}");
        let Some(tree) = crate::engine::runner::parse_text(&text, &crate::rust::Rust) else {
            return false;
        };
        let root = tree.root_node();
        let (start, end) = (before.len(), before.len() + trimmed.len());
        !root.has_error()
            && root
                .descendant_for_byte_range(start, end)
                .is_some_and(|holder| whole(holder, start, end))
    };
    let variants = [
        spelled.clone(),
        alone(&spelled, "{ $1!{} }"),
        alone(&spelled, "{ $1: __NpAny }"),
        alone(&spelled, "{ $1 => __NpAny }"),
    ];
    for trimmed in variants {
        if let Some((before, after)) = PLACES.iter().find(|place| fits(&trimmed, place)) {
            return Ok((
                format!("{before}{trimmed}{after}"),
                before.len(),
                before.len() + trimmed.len(),
            ));
        }
    }
    Err("it is no Rust expression, statement, item, impl member, type or match arm".into())
}

fn whole(holder: tree_sitter::Node, start: usize, end: usize) -> bool {
    if holder.start_byte() == start && holder.end_byte() == end {
        return true;
    }
    let mut cursor = holder.walk();
    let touching: Vec<_> = holder
        .children(&mut cursor)
        .filter(|child| child.end_byte() > start && child.start_byte() < end)
        .collect();
    !touching.is_empty()
        && touching
            .iter()
            .all(|child| child.start_byte() >= start && child.end_byte() <= end)
}

/// The snippet with each metavariable that stands alone in braces written as `by` says, so it reads where a bare
/// name may not stand: as an item (`{ $1!{} }`, the body of an `impl`, `trait` or `mod`), a struct field
/// (`{ $1: __NpAny }`) or a match arm (`{ $1 => __NpAny }`). The pattern reads each back as the metavariable.
fn alone(snippet: &str, by: &str) -> String {
    static ALONE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\{\s*(__np_(?:one|many)_[A-Z0-9_]+)\s*\}").expect("regex"));
    ALONE.replace_all(snippet, by).into_owned()
}

/// The kind of node a snippet stands for, none for a lone metavariable, or why it cannot be a pattern.
pub fn pattern(snippet: &str) -> Result<Option<String>, String> {
    let compiled = crate::custom::rust::pattern::compile(snippet)?;
    Ok(compiled.kind().map(str::to_string))
}
