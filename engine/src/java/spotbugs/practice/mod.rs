//! SpotBugs detectors that judge one construct on its own, each measured on test code: FindArgumentAssertions
//! (`arguments`), FindAssertionsWithSideEffects (`effects`), InheritanceUnsafeGetResource (`resources`),
//! ConfusedInheritance (`confused`) and NumberConstructor (`numbers`).
mod arguments;
mod confused;
mod effects;
mod numbers;
mod resources;

use super::Context;
use super::idioms::{Compiled, compiled};
use crate::engine::source::named_children;
use tree_sitter::Node;

const PATTERNS: &[&str] = &[
    arguments::PATTERN,
    confused::PATTERN,
    effects::EXPRESSION,
    effects::METHOD,
    numbers::PATTERN,
    resources::PATTERN,
];

/// The first operand of an `assert`, `++` or `--`, past any comment.
fn operand(node: Node<'_>) -> Option<Node<'_>> {
    named_children(node)
        .into_iter()
        .find(|part| !part.kind().ends_with("comment"))
}

/// The conditions of a method's `assert` statements.
fn asserted<'a>(method: &Compiled<'a>) -> Vec<Node<'a>> {
    let asserts = method.nodes.iter().filter(|node| node.kind() == "assert_statement");
    asserts.filter_map(|assert| operand(*assert)).collect()
}

/// The nodes of a method inside an expression, itself included.
fn inside<'a, 'm>(method: &'m Compiled<'a>, outer: Node<'a>) -> impl Iterator<Item = Node<'a>> + 'm {
    let within = move |node: &Node| outer.start_byte() <= node.start_byte() && node.end_byte() <= outer.end_byte();
    method.nodes.iter().copied().filter(within)
}

pub fn practice<'a>(context: &Context<'a>, declared: &[Node<'a>]) {
    if !context.wants(PATTERNS) {
        return;
    }
    let text = &context.file.text;
    let marked = ["assert", "getResource", "new"].iter().any(|mark| text.contains(mark));
    for class in declared.iter().copied() {
        let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
            continue;
        };
        confused::check(context, &own, class);
        if !marked {
            continue;
        }
        let methods = compiled(context, &own, class);
        for method in &methods {
            numbers::check(context, method);
            let conditions = asserted(method);
            if !conditions.is_empty() {
                arguments::check(context, &own, class, method, &conditions);
                effects::check(context, method, &conditions);
            }
        }
        resources::check(context, &own, class, &methods);
    }
}
