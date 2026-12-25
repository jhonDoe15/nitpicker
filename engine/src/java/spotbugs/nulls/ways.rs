//! How a null reaches the place where it meets other values, which sets SpotBugs' priority for a value null on
//! some path. As measured, a null that comes straight along a way out of a branch (the empty fall-through of
//! `if (x != null) {..}`, the way of a `||` that skips to the body, the `false` way of the last test of a `&&`)
//! and meets the other values there is reported at medium priority; a null that passed code of its own first (an
//! arm of an `if`, a `break`, the value an `&&` or `||` makes) at high priority. A null on some path keeps what it
//! had through later branches and meetings, unless one of the ways brings a plain null again, which makes it high.
//! The `null` of the second arm of `?:` counts as coming straight out of a branch, that of the first arm not.
use super::effects::Unit;
use super::forward::{NULL, SOME_PATH, State};
use crate::engine::source::{children, named_children, parent};
use tree_sitter::Node;

/// The flags of what two meeting values make.
pub fn flags(a: State, b: State) -> (bool, bool) {
    match (a.tag, b.tag) {
        (NULL, NULL) => (a.branch && b.branch, false),
        (NULL, SOME_PATH) | (SOME_PATH, NULL) => (false, false),
        (SOME_PATH, SOME_PATH) => (false, a.complex && b.complex),
        (SOME_PATH, _) => (false, a.complex),
        (_, SOME_PATH) => (false, b.complex),
        (NULL, _) => (false, a.branch),
        (_, NULL) => (false, b.branch),
        _ => (false, false),
    }
}

/// Marks the nulls of a store sent along a way out of a branch.
pub fn mark(store: &mut [State]) {
    for state in store.iter_mut().filter(|state| state.tag == NULL) {
        state.branch = true;
    }
}

/// Code of its own: what arrives has passed it.
pub fn clear(store: &mut [State]) {
    for state in store.iter_mut() {
        state.branch = false;
    }
}

/// What a store sent by a block looks like where it arrives: past the constant an `&&` or `||` pushes, with the
/// nulls told whether the way ended with code evaluating `null`.
pub fn arrived(unit: &Unit, sender: usize, store: &[State], materialized: bool) -> Vec<State> {
    let mut copy = store.to_vec();
    if materialized {
        clear(&mut copy);
    }
    let tail = ends_with_null(unit, sender);
    for state in copy.iter_mut().filter(|state| state.tag == NULL) {
        state.tail = tail;
    }
    copy
}

/// The flag SpotBugs' message follows for a null stored in a variable and then meeting other values, as measured:
/// it says "null" instead of the variable when the way the null came by ended with code that evaluates `null`
/// (`z = null;` as the last statement of an arm that falls through, `X.use(null)`), except an assignment of
/// `null` closing an arm the compiled code leaves by a jump: the first arm of an `if` that has an `else`, or a
/// loop body. The value of meeting nulls on some path follows the plain null when there is one.
pub fn tail_of(a: State, b: State) -> bool {
    match (a.tag, b.tag) {
        (NULL, _) => a.tail,
        (_, NULL) => b.tail,
        (SOME_PATH, SOME_PATH) => a.tail && b.tail,
        (SOME_PATH, _) => a.tail,
        (_, SOME_PATH) => b.tail,
        _ => false,
    }
}

fn ends_with_null(unit: &Unit, block: usize) -> bool {
    let Some(last) = unit.cfg.blocks[block].steps.last() else {
        return false;
    };
    let mut found = false;
    crate::engine::source::walk(*last, |part| found |= part.kind() == "null_literal");
    if !found {
        return false;
    }
    let assigned = matches!(last.kind(), "assignment_expression")
        || last.kind() == "null_literal" && parent(*last).is_some_and(|above| above.kind() == "assignment_expression");
    let statement = crate::engine::source::ancestor(*last, &["expression_statement"]);
    // An arm is a block, or a statement written without braces.
    let arm = statement.and_then(|statement| match parent(statement) {
        Some(block) if block.kind() == "block" => Some(block),
        Some(_) => Some(statement),
        None => None,
    });
    let jumps = arm.and_then(parent).is_some_and(|holder| match holder.kind() {
        "if_statement" => {
            holder.child_by_field_name("alternative").is_some() && holder.child_by_field_name("consequence") == arm
        }
        "while_statement" | "for_statement" | "enhanced_for_statement" => holder.child_by_field_name("body") == arm,
        _ => false,
    });
    !(assigned && jumps)
}

/// Whether the block is where the two ways of an `&&`, `||` or `!` used as a value meet: each way pushed a
/// constant of its own before.
pub fn materialized(unit: &Unit, block: usize) -> bool {
    unit.cfg.blocks[block]
        .steps
        .first()
        .is_some_and(|first| match first.kind() {
            "binary_expression" => first
                .child_by_field_name("operator")
                .is_some_and(|operator| matches!(operator.kind(), "&&" | "||")),
            "unary_expression" => first
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "!"),
            _ => false,
        })
}

/// Whether the block holds code of its own: a `case` label is none.
pub fn own_code(unit: &Unit, block: usize) -> bool {
    unit.cfg.blocks[block]
        .steps
        .iter()
        .any(|step| step.kind() != "switch_label")
}

pub fn exception_of(a: State, b: State) -> bool {
    match (a.tag, b.tag) {
        (NULL | SOME_PATH, NULL | SOME_PATH) => a.exception && b.exception,
        (NULL | SOME_PATH, _) => a.exception,
        (_, NULL | SOME_PATH) => b.exception,
        _ => false,
    }
}

/// The position among the ways out of a `switch` of the case with a `default` label.
pub fn default_case(file: &crate::engine::source::SourceFile, last: Option<&Node>) -> Option<usize> {
    let switch = last
        .and_then(|last| parent(*last))
        .filter(|above| above.kind() == "switch_expression")?;
    let cases: Vec<Node> = switch
        .child_by_field_name("body")
        .map(named_children)
        .unwrap_or_default();
    cases
        .into_iter()
        .filter(|case| matches!(case.kind(), "switch_block_statement_group" | "switch_rule"))
        .position(|case| {
            children(case)
                .into_iter()
                .filter(|part| part.kind() == "switch_label")
                .any(|label| file.text_of(label).contains("default"))
        })
}

/// The way past every case of a `switch` without `default`: what may be null is forgotten, a null kept as one
/// that came by the way no case matches.
pub fn unmatched(store: &[State], quiet: Vec<State>) -> Vec<State> {
    let mut way = quiet;
    for (slot, state) in way.iter_mut().zip(store) {
        if state.tag == NULL {
            *slot = State {
                exception: true,
                ..*state
            };
        }
    }
    way
}

pub fn unmatched_nulls(store: &mut [State]) {
    for state in store.iter_mut().filter(|state| state.tag == NULL) {
        state.exception = true;
    }
}
