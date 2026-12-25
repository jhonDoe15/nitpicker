//! IncompatibleArgumentType: an argument whose type can never equal the type argument that `@CompatibleWith` names on
//! the parameter it is passed to. The name is resolved against the receiver's type arguments after capture conversion.
//! A type parameter of the method itself stands for what javac infers at the call (`inferred`). Where the engine
//! cannot infer it, or the name is a type parameter of an enclosing class of an inner class (the engine's types do
//! not carry the outer instance's type arguments), the engine hands the file back to Error Prone.
use super::Context;
use super::capture::Captures;
use super::compat::compatibility;
use super::hierarchy::super_methods;
use super::javac_print::printed;
use super::shape::{arguments, preferred};
use crate::engine::nodes::java_kinds::Tag;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::mentions;
use crate::java::types::model::{Method, Type, flag};
use tree_sitter::Node;

const NAME: &str = "IncompatibleArgumentType";
const ANNOTATION: &str = "com.google.errorprone.annotations.CompatibleWith";

/// The type argument name `@CompatibleWith` gives for each parameter of a method declared in `owner`.
fn names(index: &TypeIndex, owner: &str, method: &Method) -> Vec<Option<String>> {
    (0..method.parameters.len())
        .map(|at| {
            let kept = method
                .detail
                .parameter_kept
                .get(at)?
                .iter()
                .find(|kept| kept.name == ANNOTATION)?;
            index.element_text(owner, kept.get("value")?)
        })
        .collect()
}

/// Whether `name` is a type parameter of a class that encloses `class` with an enclosing instance.
fn of_outer_instance(index: &TypeIndex, class: &str, name: &str) -> bool {
    let mut current = class.to_string();
    while let Some(info) = index.get(&current) {
        let inner = info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) == 0
            && !info.is_interface
            && info.outer_instance != Some(false);
        let Some((outer, _)) = current.rsplit_once('.') else {
            return false;
        };
        if !inner {
            return false;
        }
        let Some(above) = index.get(outer) else { return false };
        if above.type_parameters.iter().any(|(parameter, _)| parameter == name) {
            return true;
        }
        current = outer.to_string();
    }
    false
}

/// What javac makes of a method type parameter at a call, as Error Prone reads it from the call's method type.
enum Inferred {
    Known(Type),
    /// The method's signature does not mention the parameter: Error Prone finds no type to enforce.
    Silent,
    Unknown,
}

/// Whether the argument's type stands on its own, not decided by the parameter it is passed to.
fn standalone(context: &Context, argument: Node) -> bool {
    let argument = crate::java::types::expr::unwrap(argument);
    match argument.kind() {
        "lambda_expression" | "method_reference" | "ternary_expression" | "switch_expression" => false,
        "object_creation_expression" => {
            let anonymous = crate::engine::source::named_children(argument)
                .iter()
                .any(|part| part.kind() == "class_body");
            !anonymous
                && argument
                    .child_by_field_name("type")
                    .is_none_or(|kind| !context.text(kind).replace(char::is_whitespace, "").ends_with("<>"))
        }
        "method_invocation" => {
            let captured = argument
                .child_by_field_name("object")
                .and_then(|object| context.resolver.type_of(object))
                .is_some_and(|kind| !open_free(&kind));
            if captured {
                return false;
            }
            let Some(called) = context.resolver.resolve_call(argument) else {
                return false;
            };
            let method = &called.method;
            argument.child_by_field_name("type_arguments").is_some()
                || !method
                    .type_parameters
                    .iter()
                    .any(|name| mentions(&method.generic_returns, name))
        }
        _ => true,
    }
}

/// The type javac infers for the method type parameter `name` at the call, outside classes and methods that declare
/// type parameters (the engine reads their uses as bounds). Known where the call gives it explicitly,
/// or where every parameter that mentions it is the bare type variable and the arguments there all have one same
/// standalone type: javac then infers that type, boxed. `null` arguments add nothing; with nothing else, an
/// unbounded parameter stands for `Object`.
fn inferred(context: &Context, node: Node, method: &Method, name: &str, list: &[Node]) -> Inferred {
    let place = method
        .type_parameters
        .iter()
        .position(|parameter| parameter == name)
        .unwrap_or_default();
    if let Some(given) = node.child_by_field_name("type_arguments") {
        let written = crate::engine::source::named_children(given);
        let kind = written.get(place).and_then(|kind| context.resolver.type_node(*kind));
        return kind
            .filter(|kind| {
                open_free(kind)
                    && !kind.mentions_variable()
                    && !written.get(place).is_some_and(|node| context.text(*node).contains('?'))
            })
            .map_or(Inferred::Unknown, Inferred::Known);
    }
    let in_parameters = method.generic_parameters.iter().any(|kind| mentions(kind, name));
    if !in_parameters
        && !mentions(&method.generic_returns, name)
        && !method.throws.iter().any(|kind| mentions(kind, name))
    {
        return Inferred::Silent;
    }
    let bare_return = matches!(&method.generic_returns, Type::Variable(found) if found == name);
    if !in_parameters || (mentions(&method.generic_returns, name) && !bare_return) {
        return Inferred::Unknown;
    }
    if super::assert_throws_types::generic_scope(node) {
        return Inferred::Unknown;
    }
    let mut found: Option<Type> = None;
    let last = method.generic_parameters.len().saturating_sub(1);
    for (at, kind) in method.generic_parameters.iter().enumerate() {
        if !mentions(kind, name) {
            continue;
        }
        let bare = matches!(kind, Type::Variable(found) if found == name);
        if !bare || (method.varargs && at == last) || list.len() != method.generic_parameters.len() {
            return Inferred::Unknown;
        }
        let argument = list[at];
        if crate::java::types::expr::unwrap(argument).kind() == "null_literal" {
            continue;
        }
        if !standalone(context, argument) {
            return Inferred::Unknown;
        }
        let Some(kind) = context.resolver.type_of(argument).map(Type::boxed) else {
            return Inferred::Unknown;
        };
        if kind.mentions_variable()
            || matches!(kind, Type::Null)
            || !open_free(&kind)
            || found.as_ref().is_some_and(|known| *known != kind)
        {
            return Inferred::Unknown;
        }
        found = Some(kind);
    }
    let object = Type::class("java.lang.Object");
    let unbounded = method.type_bounds.get(place).is_none_or(|bound| *bound == object);
    match found {
        Some(kind) => Inferred::Known(kind),
        None if unbounded => Inferred::Known(object),
        None => Inferred::Unknown,
    }
}

/// Whether the type has no wildcard among its arguments: a captured type prints in ways the engine does not follow.
fn open_free(kind: &Type) -> bool {
    match kind {
        Type::Class(_, given) => given
            .iter()
            .all(|part| !matches!(part, Type::Wildcard | Type::Bounded(..)) && open_free(part)),
        Type::Array(element) => open_free(element),
        Type::Wildcard | Type::Bounded(..) => false,
        _ => true,
    }
}

pub fn incompatible_argument_type(context: &Context, node: Node) {
    let list = arguments(node);
    if node.tag() != "method_invocation" || list.is_empty() {
        return;
    }
    let Some(resolved) = context.resolver.resolve_call(node) else {
        return;
    };
    let index = context.resolver.index;
    let (mut owner, mut required) = (
        resolved.declaring.clone(),
        names(index, &resolved.declaring, &resolved.method),
    );
    if required.iter().all(Option::is_none) {
        let Some(origin) = index.get(&resolved.declaring) else {
            return;
        };
        let above = super_methods(index, origin, &resolved.method)
            .into_iter()
            .map(|(class, method)| {
                (
                    class.name.clone(),
                    names(index, &class.name, method),
                    method.type_parameters.clone(),
                )
            });
        let Some((class, found, parameters)) = above
            .into_iter()
            .find(|(_, found, _)| found.iter().any(Option::is_some))
        else {
            return;
        };
        if found.iter().flatten().any(|name| parameters.contains(name)) {
            context.hand_back(NAME, node);
            return;
        }
        (owner, required) = (class, found);
    }
    let Some(declaring) = index.get(&owner) else { return };
    let captures = Captures {
        context,
        node,
        captured: Default::default(),
    };
    let Some(receiver) = captures.call_receiver(&resolved) else {
        return;
    };
    let printing = context.resolver.printing();
    let count = resolved.method.parameters.len();
    for (at, tree) in list.iter().copied().enumerate() {
        let position = if resolved.method.varargs && at + 1 >= count {
            count.saturating_sub(1)
        } else {
            at
        };
        let Some(Some(name)) = required.get(position) else {
            continue;
        };
        let target = if resolved.method.type_parameters.contains(name) {
            match inferred(context, node, &resolved.method, name, &list) {
                Inferred::Known(kind) => kind,
                Inferred::Silent => continue,
                Inferred::Unknown => {
                    context.hand_back(NAME, node);
                    continue;
                }
            }
        } else if let Some(place) = declaring
            .type_parameters
            .iter()
            .position(|(parameter, _)| parameter == name)
        {
            let Some(found) = captures.type_argument(&receiver, &owner, place) else {
                if owner != resolved.declaring {
                    context.hand_back(NAME, node);
                }
                continue;
            };
            found
        } else if of_outer_instance(index, &owner, name) {
            context.hand_back(NAME, node);
            continue;
        } else {
            continue;
        };
        let Some(source) = printing.type_of(tree) else { continue };
        let (upper_target, upper_source) = (captures.upper(&target), captures.upper(&source));
        if !captures.known(&upper_target) || !captures.known(&upper_source) {
            continue;
        }
        let Some(report) = compatibility(context, &upper_target, &upper_source, &[], &[]) else {
            continue;
        };
        let (mut source_name, mut target_name) = (captures.pretty(&source), captures.pretty(&upper_target));
        if source_name == target_name {
            source_name = captures.shown(&source);
            target_name = captures.shown(&upper_target);
        }
        let message = format!(
            "Argument '{}' should not be passed to this method. Its type {source_name} is not compatible with the required type: {target_name}.{}",
            printed(context.file, tree),
            report.extra
        );
        context.report_fixed(NAME, node, preferred(tree), &message, &[]);
    }
}
