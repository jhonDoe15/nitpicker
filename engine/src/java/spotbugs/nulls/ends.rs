//! How a method can end past a dereference: SpotBugs lowers the priority of a dereference past which the method can
//! only throw, and reports nothing for one past which it can neither return nor throw.
use super::effects::Unit;
use crate::engine::source::parent;
use crate::java::flow::cfg::Exit;
use tree_sitter::Node;

#[derive(PartialEq)]
pub enum Ends {
    Returning,
    Throwing,
    Never,
}

/// Whether the node is the value a comparison with `null` tests: the dereference SpotBugs sees in a test whose null way
/// only throws a new `NullPointerException`.
pub fn tested(node: Node) -> bool {
    parent(node).is_some_and(|test| {
        test.kind() == "binary_expression"
            && [test.child_by_field_name("left"), test.child_by_field_name("right")]
                .into_iter()
                .flatten()
                .any(|side| side.kind() == "null_literal")
    })
}

/// How the method can end once the node has run, from each block that runs it. For the test of `tested`, past the
/// way that throws.
pub fn past(unit: &Unit, node: Node) -> Ends {
    let cfg = &unit.cfg;
    let throwing: Vec<usize> = if tested(node) {
        super::must::null_throws(unit, false)
            .into_iter()
            .map(|(_, way)| way)
            .collect()
    } else {
        Vec::new()
    };
    let holds = |step: &Node| step.start_byte() <= node.start_byte() && node.end_byte() <= step.end_byte();
    let starts: Vec<usize> = (0..cfg.blocks.len())
        .filter(|block| cfg.blocks[*block].steps.iter().any(holds))
        .collect();
    if starts.is_empty() {
        return Ends::Returning;
    }
    let mut seen = vec![false; cfg.blocks.len()];
    let mut pending = starts;
    let mut thrown = false;
    while let Some(block) = pending.pop() {
        if std::mem::replace(&mut seen[block], true) || throwing.contains(&block) {
            continue;
        }
        match &cfg.blocks[block].exit {
            Exit::End if block == cfg.end || cfg.returns.contains(&block) => return Ends::Returning,
            Exit::End => thrown = true,
            Exit::Jump(to) => pending.push(*to),
            Exit::Branch(_, holds, fails) => pending.extend([*holds, *fails]),
            Exit::Any(to) => pending.extend(to.iter().copied()),
        }
    }
    if thrown { Ends::Throwing } else { Ends::Never }
}

pub fn thrown_only(unit: &Unit, node: Node) -> bool {
    past(unit, node) == Ends::Throwing
}

/// The blocks from which the body is left at some point. A block from which it never is says nothing: without this, a
/// loop without an end would count as dereferencing everything.
pub fn leaving(unit: &Unit) -> Vec<bool> {
    let blocks = &unit.cfg.blocks;
    let mut leaves = vec![false; blocks.len()];
    let mut has_grown = true;
    while has_grown {
        has_grown = false;
        for (block, code) in blocks.iter().enumerate() {
            let is_new = !leaves[block] && is_left(&code.exit, &leaves);
            leaves[block] |= is_new;
            has_grown |= is_new;
        }
    }
    leaves
}

fn is_left(exit: &Exit, leaves: &[bool]) -> bool {
    match exit {
        Exit::End => true,
        Exit::Jump(to) => leaves[*to],
        Exit::Branch(_, holds, fails) => leaves[*holds] || leaves[*fails],
        Exit::Any(all) => all.iter().any(|to| leaves[*to]),
    }
}
