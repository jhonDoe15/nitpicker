//! `cast`: a cast to the very type its operand already has, `redundant cast to String`, at the line of the cast.
//! A cast of a lambda or method reference gives its operand a type, and a type with a wildcard among its own type
//! arguments is captured, so neither is ever redundant. Types are compared as javac prints them: with type variables and type arguments.
mod needed;

use super::Lint;
use super::shown::type_shown;
use crate::engine::source::{SourceFile, children, parent};
use crate::java::fields::Fields;
use crate::java::helpers::declares_anonymous_class;
use crate::java::types::expr::unwrap;
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

pub const CAST: &str = "cast";

/// Names a cast javac would report although the code needs it (`needed`), so that the row javac gives for a file the
/// engine hands back can be dropped.
pub const NEEDED_CAST: &str = "needed-cast";

pub fn check(lint: &Lint) {
    let mut casts = Vec::new();
    crate::engine::source::walk(lint.file.tree.root_node(), |node| {
        if node.kind() == "cast_expression" {
            casts.push(node);
        }
    });
    if casts.is_empty() {
        return;
    }
    let printing = lint.resolver.linting();
    for cast in casts {
        if let Some(target) = needed_type(&printing, cast) {
            lint.report(Lint::line(cast), NEEDED_CAST, message(lint, &target));
            continue;
        }
        match redundant(&printing, cast)
            .filter(|found| found.as_ref().is_none_or(|target| !generic_outer(lint, target)))
        {
            Some(Some(target)) => lint.report(Lint::line(cast), CAST, message(lint, &target)),
            Some(None) => {}
            None => lint.hand_back(&[CAST], cast, "cast or operand type not known"),
        }
    }
}

fn message(lint: &Lint, target: &Type) -> String {
    format!("redundant cast to {}", type_shown(lint.index, target))
}

/// The raw type a cast names, when the cast is needed whether or not its operand already has that type.
fn needed_type(resolver: &Resolver, cast: Node) -> Option<Type> {
    let types: Vec<Node> = cast.children_by_field_name("type", &mut cast.walk()).collect();
    let [written] = types.as_slice() else { return None };
    let target = resolver.generic_type_node(*written)?;
    let value = unwrap(cast.child_by_field_name("value")?);
    needed::needed(resolver, cast, value, &target).then_some(target)
}

/// The cast type when the cast is redundant; nothing inside when it is not; nothing at all when it is not known.
fn redundant(resolver: &Resolver, cast: Node) -> Option<Option<Type>> {
    let mut cursor = cast.walk();
    let types: Vec<Node> = cast.children_by_field_name("type", &mut cursor).collect();
    let [written] = types.as_slice() else { return Some(None) };
    let value = unwrap(cast.child_by_field_name("value")?);
    if matches!(value.kind(), "lambda_expression" | "method_reference")
        || declares_anonymous_class(value)
        || anonymous_var(resolver, value)
        || typed_by_cast(resolver, value)
    {
        return Some(None);
    }
    if value.kind() == "field_access"
        && value
            .child_by_field_name("field")
            .is_some_and(|field| field.kind() == "this")
    {
        return None;
    }
    let target = resolver.generic_type_node(*written)?;
    if wild(&target) {
        return Some(None);
    }
    let actual = resolver.type_of(value)?;
    if needed::around_inferred(resolver, value) {
        return None;
    }
    if captured(&actual) && inferred(resolver, value) {
        return None;
    }
    if wild(&actual) || actual == Type::Null || unknown(&actual) || unknown(&target) {
        return if unknown(&actual) || unknown(&target) {
            None
        } else {
            Some(None)
        };
    }
    Some((actual == target).then_some(target))
}

/// Whether a type is the variable javac captures a wildcard to, or an array of it.
pub(super) fn captured(kind: &Type) -> bool {
    match kind {
        Type::Array(element) => captured(element),
        other => other.is_wildcard(),
    }
}

/// Whether javac can infer another type for a value than the captured variable the engine gives it: through a generic
/// method, a diamond, a conditional or a `var` local.
pub(super) fn inferred(resolver: &Resolver, value: Node) -> bool {
    let mut found = false;
    crate::engine::source::walk(value, |node| {
        found |= match node.kind() {
            "ternary_expression" | "switch_expression" => true,
            "method_invocation" => resolver
                .resolve_call(node)
                .is_none_or(|call| !call.method.type_parameters.is_empty()),
            "object_creation_expression" => crate::java::javac::classes::diamond(resolver.file, node),
            "identifier" => var_local(resolver.file, node),
            _ => false,
        };
    });
    found
}

/// Has a wildcard among its own type arguments, which javac captures: `List<?>`, not `List<List<?>>`.
fn wild(kind: &Type) -> bool {
    match kind {
        Type::Class(_, arguments) => arguments.iter().any(|argument| argument.is_wildcard()),
        _ => false,
    }
}

/// Whether a value is a call of a signature polymorphic method (`handle.invokeExact(..)`), whose result is the type it
/// is cast to.
pub(super) fn typed_by_cast(resolver: &Resolver, value: Node) -> bool {
    value.kind() == "method_invocation"
        && resolver.resolve_call(value).is_some_and(|call| {
            let of_handle = matches!(
                call.declaring.as_str(),
                "java.lang.invoke.MethodHandle" | "java.lang.invoke.VarHandle"
            );
            of_handle
                && call.method.varargs
                && call.method.name != "invokeWithArguments"
                && call.method.returns == Type::class(OBJECT)
        })
}

/// Holds a class the engine could not name.
pub(super) fn unknown(kind: &Type) -> bool {
    match kind {
        Type::Class(name, arguments) => name == "?" || name.contains('&') || arguments.iter().any(unknown),
        Type::Array(element) => unknown(element),
        _ => false,
    }
}

/// Holds an inner class of a generic class, `Outer<T>.Inner`, whose outer type arguments the engine does not keep.
pub(super) fn generic_outer(lint: &Lint, kind: &Type) -> bool {
    match kind {
        Type::Class(name, arguments) => {
            let mut current = name.as_str();
            while let Some(around) = super::shown::outer(lint.index, current) {
                if lint
                    .index
                    .get(around)
                    .is_some_and(|info| !info.type_parameters.is_empty())
                {
                    return true;
                }
                current = around;
            }
            arguments.iter().any(|argument| generic_outer(lint, argument))
        }
        Type::Array(element) => generic_outer(lint, element),
        _ => false,
    }
}

/// A local `var` set to an anonymous class instance, which has the anonymous class as its type.
fn anonymous_var(resolver: &Resolver, value: Node) -> bool {
    if value.kind() != "identifier" {
        return false;
    }
    let name = resolver.file.text_of(value);
    let mut current = value;
    while let Some(holder) = parent(current) {
        for before in children(holder)
            .into_iter()
            .take_while(|part| part.start_byte() < current.start_byte())
        {
            if before.kind() != "local_variable_declaration"
                || before
                    .field("type")
                    .is_none_or(|kind| resolver.file.text_of(kind) != "var")
            {
                continue;
            }
            let declared = before
                .children_by_field_name("declarator", &mut before.walk())
                .find(|part| {
                    part.field("name")
                        .is_some_and(|found| resolver.file.text_of(found) == name)
                });
            if let Some(declarator) = declared {
                return declarator
                    .field("value")
                    .is_some_and(|initial| declares_anonymous_class(crate::java::types::expr::unwrap(initial)));
            }
        }
        current = holder;
    }
    false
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
