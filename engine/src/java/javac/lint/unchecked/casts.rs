//! `unchecked cast`: a cast to a type that is not reifiable, from a type that does not decide its type arguments, at
//! the position javac gives the operand. Casts the engine cannot decide leave the file to javac.
mod judge;

use super::super::cast::typed_by_cast;
use super::{Unchecked, cast_reifiable, object_bound_array, object_bound_unbounded};
use crate::engine::source::SourceFile;
use crate::java::errorprone::nodes::position;
use crate::java::helpers::declares_anonymous_class;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

const HANDLE_RESULT_CHECKED_FROM: u32 = 25;

pub fn check(unchecked: &Unchecked) {
    let mut casts = Vec::new();
    crate::engine::source::walk(unchecked.lint.file.tree.root_node(), |node| {
        if node.kind() == "cast_expression" {
            casts.push(node);
        }
    });
    for cast in casts {
        match decided(unchecked, cast) {
            Some(true) => {
                let operand = cast.child_by_field_name("value").unwrap_or(cast);
                unchecked
                    .lint
                    .report(line_at(operand), super::UNCHECKED, "unchecked cast".to_string());
            }
            Some(false) => {}
            None => unchecked.hand_back(cast, "an unchecked cast the engine cannot decide"),
        }
    }
}

/// The line of the position javac gives a node.
pub fn line_at(node: Node) -> usize {
    line_of(node, position(node))
}

/// The line of the innermost node at the position, below or at `node`.
pub fn line_of(node: Node, at: usize) -> usize {
    node.descendant_for_byte_range(at, at)
        .map_or(node.start_position().row, |found| found.start_position().row)
        + 1
}

/// Whether the cast is unchecked; nothing when the engine cannot tell.
fn decided(unchecked: &Unchecked, cast: Node) -> Option<bool> {
    let resolver = unchecked.resolver;
    let types: Vec<Node> = cast.children_by_field_name("type", &mut cast.walk()).collect();
    let [written] = types.as_slice() else {
        let targets: Option<Vec<Type>> = types.iter().map(|kind| resolver.generic_type_node(*kind)).collect();
        return if targets.is_some_and(|targets| {
            targets
                .iter()
                .all(|target| unchecked.known(target) && cast_reifiable(target))
        }) {
            Some(false)
        } else {
            None
        };
    };
    let target = resolver
        .generic_type_node(*written)
        .filter(|target| unchecked.known(target))?;
    let value = unwrap(cast.child_by_field_name("value")?);
    if !object_bound_unbounded()
        && object_bound_array(&target)
        && !matches!(resolver.type_of(value), Some(Type::Class(..)))
    {
        return None;
    }
    if cast_reifiable(&target)
        || matches!(value.kind(), "lambda_expression" | "method_reference")
        || (erased_handle_result() && typed_by_cast(resolver, value))
    {
        return Some(false);
    }
    if inferred_result(unchecked, value) {
        unchecked.lint.hand_back(
            &[super::UNCHECKED, super::super::cast::CAST],
            cast,
            "a cast of a call whose result is inferred",
        );
        return Some(false);
    }
    if declares_anonymous_class(value) {
        return None;
    }
    let source = resolver
        .type_of(value)
        .filter(|source| *source == Type::Null || unchecked.known(source))?;
    if !resolver.unambiguous(cast, &source) || !resolver.unambiguous(cast, &target) {
        return None;
    }
    judge::Judge { unchecked, at: cast }.cast(&source, &target)
}

/// Whether javac gives a call of a signature polymorphic method the type it is cast to, so that the cast is never
/// unchecked. javac 25 checks it as a cast from `Object`.
fn erased_handle_result() -> bool {
    crate::java::types::project::jdk_major() < HANDLE_RESULT_CHECKED_FROM
}

/// A value whose type the engine can get wrong: a call that does not resolve or whose result javac infers, a `?:` or
/// `switch` of several types, and a `var` local, which takes such a type from its initializer.
pub(super) fn inferred_result(unchecked: &Unchecked, value: Node) -> bool {
    match value.kind() {
        "method_invocation" => unchecked.resolver.resolve_call(value).is_none_or(|call| {
            let erased = call.raw && !call.method.is_static;
            let inferred =
                |part: &Type| matches!(part, Type::Variable(name) if call.method.type_parameters.contains(name));
            !erased && call.method.generic_returns.contains(&inferred)
        }),
        "identifier" => var_local(unchecked.lint.file, value),
        "ternary_expression" => mixed_branches(unchecked, value),
        "switch_expression" => true,
        _ => false,
    }
}

/// A `?:` whose branches do not have one type, so that javac makes one up for them.
fn mixed_branches(unchecked: &Unchecked, value: Node) -> bool {
    let branch = |name: &str| value.child_by_field_name(name).map(unwrap);
    let (Some(one), Some(other)) = (branch("consequence"), branch("alternative")) else {
        return true;
    };
    if inferred_result(unchecked, one) || inferred_result(unchecked, other) {
        return true;
    }
    let (one, other) = (unchecked.resolver.type_of(one), unchecked.resolver.type_of(other));
    let object = Some(Type::class(crate::java::types::model::OBJECT));
    one.is_none()
        || other.is_none()
        || (one != object && other != object && one != other && one != Some(Type::Null) && other != Some(Type::Null))
}

pub fn var_local(file: &SourceFile, name: Node) -> bool {
    let Some(body) = crate::engine::source::ancestor(
        name,
        &[
            "method_declaration",
            "constructor_declaration",
            "lambda_expression",
            "class_body",
        ],
    ) else {
        return false;
    };
    let mut found = false;
    crate::engine::source::walk(body, |node| {
        if node.kind() == "local_variable_declaration"
            && node
                .child_by_field_name("type")
                .is_some_and(|written| file.text_of(written) == "var")
        {
            let declared = node
                .children_by_field_name("declarator", &mut node.walk())
                .filter_map(|part| part.child_by_field_name("name"))
                .any(|declared| file.text_of(declared) == file.text_of(name));
            found |= declared;
        }
    });
    found
}
