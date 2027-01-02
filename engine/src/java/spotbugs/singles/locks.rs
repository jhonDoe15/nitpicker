//! SynchronizationOnSharedBuiltinConstant, measured on test code: a `synchronized` statement on a value other code can
//! share. A value is followed through locals and through fields of the file, when every store into one agrees.
//! - DL_SYNCHRONIZATION_ON_BOOLEAN, priority 1: a `Boolean`. DL_SYNCHRONIZATION_ON_BOXED_PRIMITIVE, priority 2: another
//!   box. DL_SYNCHRONIZATION_ON_UNSHARED_BOXED_PRIMITIVE, priority 2: a field only given boxes made with `new`, and
//!   `Boolean.TRUE` or `FALSE` written in the statement itself.
//! - DL_SYNCHRONIZATION_ON_SHARED_CONSTANT, priority 2: a string literal. DL_SYNCHRONIZATION_ON_INTERNED_STRING,
//!   priority 2: a field only given what `String.intern()` returns.
use super::super::Context;
use super::super::dumb::numbers::source::{Source, placed, source};
use super::super::dumb::numbers::values::{local, local_value};
use super::super::fields::field_key;
use super::super::place;
use super::{Method, Single, side};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const BOOLEAN: &str = "DL_SYNCHRONIZATION_ON_BOOLEAN";
pub const BOXED: &str = "DL_SYNCHRONIZATION_ON_BOXED_PRIMITIVE";
pub const UNSHARED: &str = "DL_SYNCHRONIZATION_ON_UNSHARED_BOXED_PRIMITIVE";
pub const LITERAL: &str = "DL_SYNCHRONIZATION_ON_SHARED_CONSTANT";
pub const INTERNED: &str = "DL_SYNCHRONIZATION_ON_INTERNED_STRING";
pub const PATTERNS: &[&str] = &[BOOLEAN, BOXED, UNSHARED, LITERAL, INTERNED];

const DEPTH: usize = 4;

#[derive(Clone, PartialEq)]
enum Lock {
    /// The simple name of the box, and whether each was made with `new`.
    Box(String, bool),
    Literal,
    Interned,
}

fn boxed(context: &Context, node: Node) -> Option<String> {
    let name = match context.resolver.type_of(node)? {
        Type::Primitive(kind) => match kind {
            "int" => "Integer",
            "char" => "Character",
            "boolean" => "Boolean",
            "byte" => "Byte",
            "short" => "Short",
            "long" => "Long",
            "float" => "Float",
            "double" => "Double",
            _ => return None,
        }
        .to_string(),
        other => other.erased().name().strip_prefix("java.lang.")?.to_string(),
    };
    ["Integer", "Character", "Boolean", "Byte", "Short", "Long", "Float", "Double"]
        .contains(&name.as_str())
        .then_some(name)
}

fn interns(context: &Context, node: Node) -> bool {
    node.kind() == "method_invocation"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "intern")
        && context
            .resolver
            .resolve_call(node)
            .is_some_and(|call| call.declaring == "java.lang.String")
}

/// Whether a field is only given what `String.intern()` returns.
fn interned<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> bool {
    field_key(method.context, node).is_some()
        && method.known.stored(node).is_some_and(|values| {
            !values.is_empty() && values.into_iter().all(|value| interns(method.context, unwrap(value)))
        })
}

/// A box is named as the type of the local or field that holds it, when that is a box too.
fn lock<'a>(method: &Method<'_, 'a>, node: Node<'a>, depth: usize) -> Option<Lock> {
    let found = held(method, node, depth)?;
    match (found, boxed(method.context, unwrap(node))) {
        (Lock::Box(_, new), Some(name)) => Some(Lock::Box(name, new)),
        (found, _) => Some(found),
    }
}

fn held<'a>(method: &Method<'_, 'a>, node: Node<'a>, depth: usize) -> Option<Lock> {
    let context = method.context;
    let node = unwrap(node);
    if depth > DEPTH {
        return None;
    }
    if interned(method, node) {
        return Some(Lock::Interned);
    }
    if method.known.text(node).is_some() {
        return Some(Lock::Literal);
    }
    let shown = || boxed(context, node).map(|name| Lock::Box(name, false));
    match node.kind() {
        "cast_expression" => shown().or_else(|| lock(method, side(node, "value")?, depth + 1)),
        "object_creation_expression" => boxed(context, node).map(|name| Lock::Box(name, depth > 0)),
        "method_invocation" if depth > 0 && interns(context, node) => Some(Lock::Interned),
        "identifier" | "field_access" if local(context, node) => local_value(context, node)
            .and_then(|value| match lock(method, value, depth + 1)? {
                Lock::Box(name, _) => Some(Lock::Box(name, false)),
                Lock::Interned => None,
                other => Some(other),
            })
            .or_else(shown),
        "identifier" | "field_access" => {
            let written = field_key(context, node)
                .filter(|(class, name)| class == "java.lang.Boolean" && matches!(name.as_str(), "TRUE" | "FALSE"));
            if written.is_some() {
                return Some(Lock::Box("Boolean".to_string(), depth == 0));
            }
            let agreed = method.known.stored(node).and_then(|values| {
                let mut found = values.into_iter().map(|value| lock(method, value, depth + 1));
                let first = found.next()??;
                found.all(|other| other.as_ref() == Some(&first)).then_some(first)
            });
            agreed.or_else(shown)
        }
        _ => shown(),
    }
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    if node.kind() != "synchronized_statement" {
        return None;
    }
    let held = crate::engine::source::children(node)
        .into_iter()
        .find(|part| part.kind() == "parenthesized_expression")
        .map(unwrap)?;
    let found = lock(method, held, 0)?;
    let (pattern, priority, what) = match &found {
        Lock::Literal => (LITERAL, 2, "String literal"),
        Lock::Interned => (INTERNED, 2, "interned String"),
        Lock::Box(name, true) => (UNSHARED, 2, name.as_str()),
        Lock::Box(name, false) if name == "Boolean" => (BOOLEAN, 1, "Boolean"),
        Lock::Box(name, false) => (BOXED, 2, name.as_str()),
    };
    let place = match source(context, held, 0) {
        from @ (Source::Local(_) | Source::Field(..)) if matches!(found, Lock::Box(..)) => {
            placed(context, held, label, &from)
        }
        _ => place::function(label),
    };
    let arguments = if matches!(pattern, UNSHARED | BOXED) {
        vec![what.to_string(), label.to_string()]
    } else {
        vec![label.to_string()]
    };
    Some(Single {
        pattern,
        line: context.line(node),
        node,
        priority,
        message: format!("Synchronization on {what} in {label}"),
        place,
        arguments,
    })
}
