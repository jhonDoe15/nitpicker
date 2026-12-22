//! `unchecked cast`: a cast to a type that is not reifiable, from a type that does not decide its type arguments, at
//! the position javac gives the operand. Casts the engine cannot decide leave the file to javac.
use super::{Unchecked, cast_reifiable, object_bound_array, object_bound_unbounded};
use crate::engine::source::children;
use crate::java::errorprone::nodes::position;
use crate::java::types::expr::{Call, unwrap};
use crate::java::types::model::{OBJECT, Type};
use tree_sitter::Node;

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
                unchecked.lint.report(line_at(operand), super::UNCHECKED, "unchecked cast".to_string());
            }
            Some(false) => {}
            None => unchecked.hand_back(cast, "an unchecked cast the engine cannot decide"),
        }
    }
}

/// The line of the position javac gives a node.
pub fn line_at(node: Node) -> usize {
    let at = position(node);
    node.descendant_for_byte_range(at, at).map_or(node.start_position().row, |found| found.start_position().row) + 1
}

/// Whether the cast is unchecked; nothing when the engine cannot tell.
fn decided(unchecked: &Unchecked, cast: Node) -> Option<bool> {
    let resolver = unchecked.resolver;
    let types: Vec<Node> = cast.children_by_field_name("type", &mut cast.walk()).collect();
    let [written] = types.as_slice() else {
        let targets: Option<Vec<Type>> = types.iter().map(|kind| resolver.generic_type_node(*kind)).collect();
        return if targets.is_some_and(|targets| targets.iter().all(|target| unchecked.known(target) && cast_reifiable(target))) { Some(false) } else { None };
    };
    let target = resolver.generic_type_node(*written).filter(|target| unchecked.known(target))?;
    let value = unwrap(cast.child_by_field_name("value")?);
    if !object_bound_unbounded() && object_bound_array(&target) && !matches!(resolver.type_of(value), Some(Type::Class(..))) {
        return None;
    }
    if cast_reifiable(&target) {
        if through_raw(unchecked, value) {
            unchecked.lint.hand_back(&[super::super::cast::CAST], cast, "a cast of a call through a raw type, whose result javac erases");
        }
        return Some(false);
    }
    if matches!(value.kind(), "lambda_expression" | "method_reference") {
        return Some(false);
    }
    if erased_result(unchecked, value) {
        unchecked.lint.hand_back(&[super::UNCHECKED, super::super::cast::CAST], cast, "a cast of a call whose result holds a type variable");
        return Some(false);
    }
    if anonymous(value) {
        return None;
    }
    let source = resolver.type_of(value).filter(|source| *source == Type::Null || unchecked.known(source))?;
    judged(unchecked, &source, &target)
}

/// A value whose type the engine can get wrong for both `unchecked` and `cast`: a call whose result is a type variable
/// where it is called (the engine can give `List<T>.get` its erasure, `Object`), a generic method called through a
/// raw type, `getClass()`
/// (`Class<? extends X>` to javac), and a `var` local, which takes such a type from its initializer.
fn erased_result(unchecked: &Unchecked, value: Node) -> bool {
    match value.kind() {
        "method_invocation" => unchecked.resolver.resolve_call(value).is_none_or(|call| {
            let map = unchecked.lint.index.member_map(&call.receiver, &call.declaring);
            generic_through_raw(&call) || call.method.name == "getClass" || call.method.generic_returns.substitute(&map).mentions_variable()
        }),
        "identifier" => var_local(unchecked, value),
        _ => false,
    }
}

/// A generic method called through a raw type, whose result javac erases: `(String[]) raw.toArray(new String[0])`.
fn through_raw(unchecked: &Unchecked, value: Node) -> bool {
    value.kind() == "method_invocation" && unchecked.resolver.resolve_call(value).is_some_and(|call| generic_through_raw(&call))
}

fn generic_through_raw(call: &Call) -> bool {
    call.raw && !call.method.type_parameters.is_empty()
}

fn var_local(unchecked: &Unchecked, name: Node) -> bool {
    let file = unchecked.lint.file;
    let Some(body) = crate::engine::source::ancestor(name, &["method_declaration", "constructor_declaration", "lambda_expression", "class_body"]) else { return false };
    let mut found = false;
    crate::engine::source::walk(body, |node| {
        if node.kind() == "local_variable_declaration" && node.child_by_field_name("type").is_some_and(|written| file.text_of(written) == "var") {
            let declared = node.children_by_field_name("declarator", &mut node.walk()).filter_map(|part| part.child_by_field_name("name")).any(|declared| file.text_of(declared) == file.text_of(name));
            found |= declared;
        }
    });
    found
}

fn anonymous(value: Node) -> bool {
    value.kind() == "object_creation_expression" && children(value).iter().any(|part| part.kind() == "class_body")
}

/// javac's verdict for a cast from `source` to a target that is not reifiable. The engine can lose a bounded wildcard
/// of a declared type (`Iterator<? extends E>` read as `Iterator<E>`), so a source with type arguments decides only
/// where a `?` or a bound is still there.
fn judged(unchecked: &Unchecked, source: &Type, target: &Type) -> Option<bool> {
    if *source == Type::Null || (source == target && !matches!(source, Type::Class(_, arguments) if !arguments.is_empty())) {
        return Some(false);
    }
    match (source, target) {
        (Type::Class(..) | Type::Array(_), Type::Variable(_)) => Some(true),
        (Type::Array(from), Type::Array(to)) => judged(unchecked, from, to),
        (Type::Class(name, arguments), Type::Array(_)) if arguments.is_empty() && plain(unchecked, name) => Some(true),
        (Type::Class(from, arguments), Type::Class(to, wanted)) => class_cast(unchecked, (from, arguments), (to, wanted)),
        _ => None,
    }
}

fn class_cast(unchecked: &Unchecked, (from, arguments): (&str, &[Type]), (to, wanted): (&str, &[Type])) -> Option<bool> {
    let index = unchecked.lint.index;
    let source = Type::Class(from.to_string(), arguments.to_vec());
    if arguments.is_empty() {
        if index.generic(from) {
            return None;
        }
        if index.is_subtype(from, to) {
            return index.arguments_as(&source, to).filter(|seen| seen == wanted).map(|_| false);
        }
        return plain(unchecked, from).then_some(true);
    }
    let wild = arguments.iter().any(|given| matches!(given, Type::Wildcard | Type::Bounded(..)));
    if from == to && wild {
        let widened = arguments.iter().zip(wanted).all(|(given, asked)| given == asked || matches!(given, Type::Wildcard | Type::Bounded(..)));
        return widened.then_some(true);
    }
    None
}

/// A class with no generic class among its supertypes: a cast from it decides nothing about type arguments.
fn plain(unchecked: &Unchecked, class: &str) -> bool {
    let index = unchecked.lint.index;
    class == OBJECT
        || (index.complete(class)
            && index.lineage(class).iter().all(|name| index.get(name).is_some_and(|info| info.type_parameters.is_empty() && info.generic_supers.iter().all(|kind| matches!(kind, Type::Class(_, arguments) if arguments.is_empty())))))
}
