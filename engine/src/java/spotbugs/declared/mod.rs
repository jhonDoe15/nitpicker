//! SpotBugs patterns that read declarations more than code: ThrowingExceptions (`throwing`),
//! PreferZeroLengthArrays (`arrays`), the inner class part of UnreadFields (`inner`), RedundantInterfaces
//! (`interfaces`) and DateFormatStringChecker (`dates`).
mod arrays;
mod dates;
mod inner;
mod interfaces;
mod throwing;

use super::Context;
use super::idioms::compiled;
use crate::java::javac::locals as javac_locals;
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

/// The scopes of the file's local variables, built on first use.
fn scopes<'c, 'a>(context: &'c Context<'a>) -> &'c javac_locals::Scopes<'a> {
    context
        .scopes
        .get_or_init(|| javac_locals::Scopes::of(context.file, context.file.tree.root_node()))
}

pub const PATTERNS: &[&str] = &[
    throwing::RUNTIME,
    throwing::BASIC,
    throwing::THROWABLE,
    arrays::PATTERN,
    inner::PATTERN,
    interfaces::PATTERN,
    dates::PATTERN,
];

pub fn declared<'a>(context: &Context<'a>, class: Node<'a>) {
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
    inner::check(context, &own, class);
    interfaces::check(context, &own, class);
    if !context.wants(&[
        throwing::RUNTIME,
        throwing::BASIC,
        throwing::THROWABLE,
        arrays::PATTERN,
        dates::PATTERN,
    ]) {
        return;
    }
    let mut lambdas = std::collections::HashSet::new();
    let methods: Vec<_> = compiled(context, &own, class)
        .into_iter()
        .filter(|method| !method.lambda || lambdas.insert(method.member.id()))
        .collect();
    throwing::check(context, &own, &methods);
    arrays::check(context, &methods);
    dates::check(context, &methods);
}
