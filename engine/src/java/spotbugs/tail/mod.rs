//! Small SpotBugs detectors of the long tail, one per module: IDivResultCastToDouble (`casts`), WaitInLoop
//! (`waits`), StartInConstructor (`starts`), MutableEnum (`enums`), FindDoubleCheck (`doubles`) and FindOverridableMethodCall (`overridable`).
mod booleans;
mod casts;
mod doubles;
mod enums;
mod io;
mod locks;
mod loops;
mod overridable;
mod repeated;
mod starts;
mod varargs;
mod waits;

use super::Context;
use super::idioms::compiled;
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    io::APPEND,
    io::jdbc::PARAMETER,
    io::jdbc::RESULT,
    casts::DIVISION,
    casts::CEIL,
    casts::ROUND,
    locks::RULE,
    varargs::RULE,
    repeated::PATTERN,
    waits::UNCONDITIONAL,
    waits::WAIT,
    waits::AWAIT,
    waits::NOTIFY,
    starts::START,
    enums::SETTER,
    enums::MUTABLE,
    doubles::DOUBLE,
    doubles::PARTIAL,
    loops::RULE,
    booleans::RULE,
    overridable::CONSTRUCTOR,
    overridable::CLONE,
    overridable::READ_OBJECT,
];

pub fn tail<'a>(context: &Context<'a>, class: Node<'a>) {
    if !context.wants(PATTERNS) {
        return;
    }
    let declared = TYPE_DECLARATIONS.contains(&class.kind())
        || matches!(class.kind(), "object_creation_expression" | "enum_constant");
    let Some(own) = context
        .resolver
        .scope
        .names
        .get(&class.id())
        .cloned()
        .filter(|_| declared)
    else {
        return;
    };
    let methods = compiled(context, &own, class);
    io::check(context, &methods);
    casts::check(context, &methods);
    locks::check(context, &own, &methods);
    varargs::check(context, &methods);
    repeated::check(context, &methods);
    waits::check(context, &methods);
    starts::check(context, &own, class, &methods);
    enums::check(context, &own, class);
    doubles::check(context, &own, &methods);
    loops::check(context, &methods);
    booleans::check(context, &methods);
    overridable::check(context, &own, &methods);
}

/// The calls and other nodes of a method in the order of the instructions javac writes for them: an expression
/// after the expressions it is made of.
fn in_order<'a>(nodes: &[Node<'a>]) -> Vec<Node<'a>> {
    let mut ordered = nodes.to_vec();
    ordered.sort_by_key(|node| (node.end_byte(), std::cmp::Reverse(node.start_byte())));
    ordered
}
