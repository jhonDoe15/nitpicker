//! Which functions Node still judges by themselves: those whose branches may repeat each other, and those that compare
//! a call with a number. It may keep a function that Node then finds nothing in, and never drops one with a finding.
mod branches;
mod names;

use super::tree::{Node, Tree, contains};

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

pub fn is_judged_alone(function: &Tree) -> bool {
    contains(function, &compares_a_call, &|_| false) || branches::may_repeat(function)
}
