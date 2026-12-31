//! Which functions Node still asks about by themselves: those whose branches repeat each other, and those that compare
//! a call with a number. A function that crashes the check is kept, so that the rule itself reports the crash.
use super::tree::{Node, Tree, contains};
use crate::branches::{Function, branch_findings};
use crate::engine::guard;
use std::collections::HashSet;

const COMPARISONS: [&str; 8] = ["==", "!=", "===", "!==", "<", "<=", ">", ">="];

fn is_number(node: &Node) -> bool {
    if node.is("unary") && node.value_is("-") {
        return node.children.first().is_some_and(|operand| is_number(operand));
    }
    node.is("literal") && node.literal.as_deref() == Some("number")
}

fn compares_a_call(node: &Tree) -> bool {
    let compares = node.is("binary") && node.value.as_deref().is_some_and(|value| COMPARISONS.contains(&value));
    compares
        && matches!(&node.children[..], [left, right, ..]
            if (left.is("call") && is_number(right)) || (right.is("call") && is_number(left)))
}

pub fn is_judged_alone(file: &str, function: &Tree) -> bool {
    let has_repeats = || {
        let addressed = HashSet::new();
        let tree = function;
        guard::caught(|| branch_findings(&Function { file, tree, addressed })).map_or(true, |found| !found.is_empty())
    };
    contains(function, &compares_a_call, &|_| false) || has_repeats()
}
