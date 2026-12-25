//! Text read from a file, or a comment, split on `"\n"` alone, which leaves a `\r` on every line of a CRLF file.
use super::{Call, Syntax};
use regex::Regex;
use std::sync::LazyLock;

const SEARCHES: [&str; 2] = ["indexOf", "lastIndexOf"];

pub struct Table {
    /// A newline as `Syntax::literal` gives it.
    pub newline: &'static str,
    /// The argument count a search must have, when only one count counts.
    pub search_arguments: Option<usize>,
    /// A member that holds comment text, and what its owner's name must match.
    pub comment: Option<(&'static str, &'static LazyLock<Regex>)>,
    /// How many expressions are read on the way from a split text back to the read of the file.
    pub max_values: usize,
    pub aware: &'static LazyLock<Regex>,
}

fn is_newline<S: Syntax>(syntax: &S, table: &Table, node: S::Node) -> bool {
    syntax.literal(node).as_deref() == Some(table.newline) || syntax.newline_pattern(node)
}

fn cuts_at_newline<S: Syntax>(syntax: &S, table: &Table, call: &Call<S::Node>) -> bool {
    let Some(first) = call.arguments.first().copied() else {
        return false;
    };
    if call.method == "split" {
        let constant = || syntax.constant(first).as_deref() == Some(table.newline);
        return call.arguments.len() == 1 && (constant() || is_newline(syntax, table, first));
    }
    SEARCHES.contains(&call.method.as_str())
        && table.search_arguments.is_none_or(|count| call.arguments.len() == count)
        && is_newline(syntax, table, first)
}

fn comes_from_file<S: Syntax>(syntax: &S, table: &Table, node: S::Node) -> bool {
    let mut next = Some(node);
    for _ in 0..table.max_values {
        let Some(value) = next
            .and_then(|node| syntax.resolve(node))
            .map(|value| syntax.unwrap(value))
        else {
            return false;
        };
        if syntax.reads_file(value) {
            return true;
        }
        next = syntax.text_step(value);
    }
    false
}

fn is_comment<S: Syntax>(syntax: &S, table: &Table, node: S::Node) -> bool {
    let Some((member, owner_name)) = table.comment else {
        return false;
    };
    syntax
        .property(syntax.unwrap(node))
        .is_some_and(|(owner, name)| name == member && owner_name.is_match(&syntax.variable(owner).unwrap_or_default()))
}

fn holds_outside_text<S: Syntax>(syntax: &S, table: &Table, node: S::Node) -> bool {
    comes_from_file(syntax, table, node)
        || syntax
            .bindings(node)
            .into_iter()
            .any(|value| comes_from_file(syntax, table, value))
        || is_comment(syntax, table, node)
}

pub fn find<S: Syntax>(syntax: &S, table: &Table) -> Vec<S::Node> {
    syntax
        .calls()
        .into_iter()
        .filter(|call| cuts_at_newline(syntax, table, call) && holds_outside_text(syntax, table, call.receiver))
        .filter(|call| !syntax.unit_mentions(call.node, table.aware))
        .map(|call| call.node)
        .collect()
}
