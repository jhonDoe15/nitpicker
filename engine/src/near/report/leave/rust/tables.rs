//! Queries on different tables or columns of a `table!` module.
use super::Match;
use crate::near::tree::{Node, Tree, compare_text};
use crate::near::walk::nodes;
use fancy_regex::Regex;
use std::collections::{BTreeSet, HashSet};
use std::sync::LazyLock;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("pattern")
}

static PATH: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9_]+(?:::[A-Za-z0-9_]+)+(?![A-Za-z0-9_]|\s*\()"));
static OWN_ITEM: LazyLock<Regex> = LazyLock::new(|| pattern(r"\.rs::(?:[^!~]+::)?table$"));
static QUERY_TABLE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?<module>(?:^|::)(?<table>[A-Za-z0-9_]+)!?)::dsl::\k<table>$"));
const TABLE: &str = "::table";

fn without_query_module(path: &str) -> String {
    QUERY_TABLE
        .replace(path, "${module}::table")
        .replacen("::dsl::", "::", 1)
}

fn paths_of(node: &Node) -> Vec<String> {
    if node.literal.is_some() {
        return Vec::new();
    }
    let item = node.item.as_deref().unwrap_or("");
    let placed: Vec<&str> = item.split(' ').filter(|word| !word.starts_with('?')).collect();
    let own = placed.iter().any(|word| OWN_ITEM.is_match(word).unwrap_or(false));
    let value = node.value.as_deref().unwrap_or("");
    let written: Vec<&str> = if own {
        Vec::new()
    } else {
        PATH.find_iter(value)
            .filter_map(Result::ok)
            .map(|path| path.as_str())
            .collect()
    };
    written.into_iter().chain(placed).map(without_query_module).collect()
}

fn written_paths(root: &Tree) -> Vec<String> {
    let nodes = nodes(root);
    let called: HashSet<*const Node> = nodes
        .iter()
        .filter(|node| node.is("call"))
        .filter_map(|node| node.children.first())
        .map(std::sync::Arc::as_ptr)
        .collect();
    nodes
        .into_iter()
        .filter(|node| !(node.is("name") && called.contains(&std::sync::Arc::as_ptr(node))))
        .flat_map(|node| paths_of(node))
        .collect()
}

fn module_of(path: &str) -> &str {
    &path[..path.rfind("::").unwrap_or(0)]
}

fn table_parts(node: &Tree, tables: &HashSet<String>) -> Vec<String> {
    let parts: BTreeSet<String> = written_paths(node)
        .into_iter()
        .filter(|path| {
            let module = module_of(path);
            module.ends_with('!') || tables.contains(module)
        })
        .collect();
    let mut parts: Vec<String> = parts.into_iter().collect();
    parts.sort_by(|left, right| compare_text(left, right));
    parts
}

pub(super) fn differ(found: &Match) -> bool {
    let tables: HashSet<String> = found
        .pair
        .iter()
        .flat_map(|side| written_paths(&side.unit.tree))
        .filter(|path| path.ends_with(TABLE) && !OWN_ITEM.is_match(path).unwrap_or(false))
        .map(|path| module_of(&path).to_owned())
        .collect();
    found
        .finding
        .parameters
        .iter()
        .any(|hole| table_parts(&hole.left, &tables) != table_parts(&hole.right, &tables))
}
