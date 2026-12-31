//! The pairs that are no copy to share: left to the exact copy check, apart by design, or what a type or a contract
//! makes anyone write.
mod apart;
mod bodies;
mod contracts;
mod families;
mod rust;

use super::Match;
use crate::near::keys::{OWN, key_of};
use crate::near::walk::nodes;
use regex::Regex;
use std::sync::LazyLock;

const MINIMUM_LINES: i64 = 5;
const MINIMUM_TOKENS: i64 = 100;
const MINIMUM_EXACT_TOKENS: i64 = 50;

static JVM_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:java|kts?)$").expect("pattern"));

fn is_jvm_file(file: &str) -> bool {
    JVM_FILE.is_match(file)
}

fn has_clone_tokens(found: &Match) -> bool {
    let normalized = |node: &crate::near::tree::Node| {
        node.children.is_empty()
            && (node.is("name")
                || (node.is("literal") && matches!(node.literal.as_deref(), Some("string" | "number" | "char"))))
    };
    let finding = &found.finding;
    finding.verdict == "same"
        || (finding.verdict == "parameterizable"
            && finding
                .parameters
                .iter()
                .all(|hole| normalized(&hole.left) && normalized(&hole.right)))
}

fn name_lengths(tree: &crate::near::tree::Tree) -> Vec<usize> {
    let body = tree.children.last().expect("a function has a body");
    nodes(body)
        .into_iter()
        .filter(|node| node.is("name"))
        .map(|node| {
            let text = node.text.as_deref().unwrap_or("");
            text.split("::").flat_map(|part| part.split('.')).count()
        })
        .collect()
}

fn is_left_to_clone_analyzer(found: &Match) -> bool {
    if !has_clone_tokens(found) || found.finding.rewritten {
        return false;
    }
    let [here, other] = found.pair.map(|side| side.unit);
    let exact = key_of(&here.tree, &OWN) == key_of(&other.tree, &OWN);
    let tokens = if exact { MINIMUM_EXACT_TOKENS } else { MINIMUM_TOKENS };
    [here, other]
        .iter()
        .all(|unit| unit.end - unit.start + 1 >= MINIMUM_LINES && unit.tokens >= tokens)
        && name_lengths(&here.tree) == name_lengths(&other.tree)
}

pub(super) fn is_copy(found: &Match, exact_reported: bool) -> bool {
    !((!exact_reported && is_left_to_clone_analyzer(found))
        || families::is_type_specialized(found)
        || contracts::is_boilerplate(found)
        || found.pair.iter().any(|side| side.unit.excepted)
        || apart::is_kept_apart(found)
        || bodies::only_pass_on_call(found)
        || bodies::only_fill_fields(found)
        || bodies::are_overloads_that_pass_on(found)
        || rust::is_separate(found))
}
