//! The whole-number patterns of DumbMethods: bit operations and comparisons with constants.
pub mod bits;
pub mod compares;
pub mod source;
pub mod stores;
pub mod values;

use super::super::{Context, puzzlers};
use super::found::Findings;
use std::collections::HashSet;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    bits::IOR,
    bits::ADD,
    bits::VACUOUS,
    bits::REM,
    compares::VACUOUS,
    compares::INT_VALUE,
    compares::SIGNED_BYTE,
    compares::NONNEGATIVE,
];

/// The tests of a method that the tests before them left a nonnegative value, for the comparisons that check them
/// against a constant of 0 or less (`values::conditions` follows the values), and the remainders and `>>>` of such a
/// value.
pub fn narrowed(context: &Context, method: Node, nodes: &[Node]) -> HashSet<usize> {
    let against_zero = |node: &Node| {
        node.kind() == "binary_expression"
            && ["left", "right"].iter().any(|side| {
                node.child_by_field_name(side)
                    .and_then(|side| values::whole(context, side))
                    .is_some_and(|constant| constant <= 0)
            })
    };
    let compared = context.wants(&[compares::NONNEGATIVE]) && nodes.iter().any(against_zero);
    if !compared && !puzzlers::guarded(context, nodes) {
        return HashSet::new();
    }
    super::super::values::conditions::nonnegative_tests(context, method)
}

pub fn check<'a>(
    context: &Context<'a>,
    node: Node<'a>,
    label: &str,
    narrowed: &HashSet<usize>,
    found: &mut Findings<'a>,
) {
    match node.kind() {
        "binary_expression" => {
            bits::check(context, node, label, found);
            compares::check(context, node, label, narrowed, found);
        }
        "assignment_expression" => bits::check(context, node, label, found),
        _ => {}
    }
}
