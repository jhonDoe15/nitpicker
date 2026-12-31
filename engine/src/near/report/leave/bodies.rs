//! Bodies that only fill fields, hand their arguments on, or pass one call through.
mod calls;

use super::{Match, is_jvm_file};
use crate::near::tree::{Node, Tree};
use crate::near::walk::nodes;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

use calls::is_plain_value;
pub(super) use calls::only_pass_on_call;

static CONSTRUCTOR_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.(?:<init>\(.*|constructor)$").expect("pattern"));
static TYPE_LIST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\([^()]*(?:\([^()]*\)[^()]*)*\)(?:#[0-9]+)?$").expect("pattern"));
const BRANCHES_WORTH_SHARING: usize = 2;
const BOXED: [(&str, &str); 8] = [
    ("Boolean", "boolean"),
    ("Byte", "byte"),
    ("Character", "char"),
    ("Double", "double"),
    ("Float", "float"),
    ("Integer", "int"),
    ("Long", "long"),
    ("Short", "short"),
];

fn is_call(node: &Node) -> bool {
    node.is("call") || node.is("new")
}

fn is_passed_on(value: &Tree) -> bool {
    let holds_call = |part: &Tree| is_call(part) || part.children.iter().any(|child| is_call(child));
    let parts: &[Tree] = if is_call(value) {
        &value.children
    } else {
        std::slice::from_ref(value)
    };
    is_plain_value(value) && !parts.iter().any(holds_call)
}

fn only_fills(statement: &Node) -> bool {
    let Some(done) = statement.children.first().filter(|_| statement.is("evaluate")) else {
        return false;
    };
    let store = done.is("assign")
        && done.value_is("=")
        && (done.children[0].is("name") || done.children[0].children.first().is_some_and(|child| child.is("this")))
        && is_passed_on(&done.children[1]);
    let other_constructor = done.is("call")
        && done.children.split_first().is_some_and(|(callee, given)| {
            matches!(callee.value.as_deref(), Some("super" | "this")) && given.iter().all(is_passed_on)
        });
    store || other_constructor
}

pub(super) fn only_fill_fields(found: &Match) -> bool {
    let [here, other] = found.pair.map(|side| {
        let class = CONSTRUCTOR_END.replace(&side.unit.name, "");
        format!("{}#{class}", side.unit.file)
    });
    here != other
        && found.pair.iter().all(|side| {
            if !CONSTRUCTOR_END.is_match(&side.unit.name) {
                return false;
            }
            let run = found.finding.run.map(|run| run[side.side]);
            side.unit.tree.children[2]
                .children
                .iter()
                .filter(|statement| {
                    run.is_none_or(|(start, end)| {
                        statement.start.is_some_and(|first| first <= end)
                            && statement.end.is_some_and(|last| last >= start)
                    })
                })
                .all(|statement| only_fills(statement))
        })
}

fn type_of(parameter: &Node) -> &str {
    let written = parameter.children.first().and_then(|kind| kind.value.as_deref());
    let written = written.unwrap_or("undefined");
    BOXED
        .iter()
        .find(|(boxed, _)| *boxed == written)
        .map_or(written, |(_, plain)| plain)
}

fn only_passes_on(tree: &Tree, names: &HashSet<&str>) -> bool {
    let nodes = nodes(&tree.children[2]);
    let named = |node: &Tree| node.is_bound() && node.value.as_deref().is_some_and(|value| names.contains(value));
    let uses = nodes.iter().filter(|node| named(node)).count();
    let given = nodes
        .iter()
        .filter(|node| is_call(node))
        .flat_map(|node| node.children.iter().skip(1))
        .filter(|node| named(node))
        .count();
    let branches = nodes
        .iter()
        .filter(|node| {
            matches!(&*node.kind, "if" | "for" | "foreach" | "while" | "do" | "conditional")
                || matches!(node.value.as_deref(), Some("switch" | "when" | "&&" | "||" | "?:"))
        })
        .count();
    given > 0 && given == uses && branches < BRANCHES_WORTH_SHARING
}

fn passes_on_changed(here: &Tree, other: &Tree) -> bool {
    let others = &other.children[1].children;
    let changed: Vec<&Tree> = here.children[1]
        .children
        .iter()
        .enumerate()
        .filter(|(at, parameter)| type_of(parameter) != type_of(&others[*at]))
        .map(|(_, parameter)| parameter)
        .collect();
    let takes_any = changed
        .iter()
        .any(|parameter| matches!(type_of(parameter), "Object" | "Any" | "Any?"));
    let names = changed
        .iter()
        .flat_map(|parameter| nodes(parameter))
        .filter(|node| node.is_bound())
        .filter_map(|node| node.value.as_deref())
        .collect();
    !takes_any && only_passes_on(here, &names)
}

pub(super) fn are_overloads_that_pass_on(found: &Match) -> bool {
    let [here, other] = found.pair.map(|side| side.unit);
    let method = |unit: &super::super::Unit| format!("{}#{}", unit.file, TYPE_LIST.replace(&unit.name, ""));
    found.finding.run.is_none()
        && found
            .finding
            .parameters
            .iter()
            .all(|hole| hole.left.is("type") && hole.right.is("type"))
        && is_jvm_file(&here.file)
        && !here.name.contains(".<init>(")
        && method(here) == method(other)
        && here.tree.children[1].children.len() == other.tree.children[1].children.len()
        && passes_on_changed(&here.tree, &other.tree)
        && passes_on_changed(&other.tree, &here.tree)
}
