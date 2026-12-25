//! The pieces of AssertThrowsMinimizer's fix: the hoisted variables' types as javac prints them, and the `throws` it
//! adds to the method.
use super::Context;
use super::fix_helpers::qualify_type;
use super::fixes::Fix;
use super::positions::arguments;
use crate::engine::source::{children, named_children};
use crate::java::types::model::Bindings;
use crate::java::types::model::mentions;
use crate::java::types::model::{Method, Type};
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

/// `SuggestedFixes.qualifyType` for a type: each class named as it can be written in the method.
pub(super) fn written(context: &Context, at: Node, kind: &Type, fix: &mut Fix) -> String {
    match kind {
        Type::Class(name, arguments) => {
            let base = qualify_type(context, at, name, fix);
            if arguments.is_empty() {
                return base;
            }
            let shown: Vec<String> = arguments
                .iter()
                .map(|argument| written(context, at, argument, fix))
                .collect();
            format!("{base}<{}>", shown.join(", "))
        }
        Type::Array(element) => format!("{}[]", written(context, at, element, fix)),
        Type::Bounded(lower, bound) => format!(
            "? {} {}",
            if *lower { "super" } else { "extends" },
            written(context, at, bound, fix)
        ),
        other => super::qualify::qualify_type(context, at, other),
    }
}

/// The type javac gives the hoisted value, as printed and as the engine reads it with type variables standing for their
/// bounds; `None` where it would hold a captured or inferred type the engine does not know as javac prints it.
pub(super) fn hoisted_type(context: &Context, site: Node) -> Option<(Type, Type)> {
    let resolver = &context.resolver;
    let kind = site_type(resolver, site)?;
    let object = site
        .child_by_field_name("object")
        .filter(|_| matches!(site.kind(), "method_invocation" | "field_access"));
    let generic = site.kind() == "method_invocation"
        && resolver
            .resolve_call(site)
            .is_none_or(|call| !inferred_from_arguments(context, site, &call.method));
    let wildcards = resolver.wildcards();
    let typed = |object: Node| {
        [resolver.type_of(object), wildcards.type_of(object)]
            .iter()
            .any(|kind| kind.as_ref().is_some_and(|kind| kind.has_wildcard() || variable(kind)))
    };
    let captured = object.is_some_and(|object| typed(object) || !field_declared_plain(context, object));
    if kind.has_wildcard() || generic || captured {
        return None;
    }
    if !generic_scope(site) {
        return Some((kind.clone(), kind));
    }
    let kept = kept_type(context, site)?;
    let declared = |name: &str| crate::java::types::scope::type_parameter(context.file, site, name).is_some();
    (!kept.has_wildcard() && agrees(&kept, &kind) && variables(&kept).iter().all(|name| declared(name)))
        .then_some((kept, kind))
}

fn site_type(resolver: &Resolver, site: Node) -> Option<Type> {
    match site.kind() {
        "object_creation_expression" => {
            let written = site.child_by_field_name("type")?;
            let diamond = written.kind() == "generic_type"
                && named_children(written)
                    .into_iter()
                    .any(|part| part.kind() == "type_arguments" && part.named_child_count() == 0);
            if diamond {
                resolver
                    .type_of(site)
                    .filter(|kind| matches!(kind, Type::Class(_, arguments) if !arguments.is_empty()))
            } else {
                resolver.type_node(written)
            }
        }
        _ => resolver.type_of(site),
    }
}

/// The site's type with the type variables in scope kept, as javac has it.
pub(super) fn kept_type(context: &Context, site: Node) -> Option<Type> {
    if site.kind() == "method_invocation" {
        kept_return(context, site)
    } else {
        site_type(&context.resolver.symbolic(), site)
    }
}

/// A call's result with the type variables of the receiver's type kept: the declared result with the declaring class's
/// type parameters replaced by the receiver's type arguments as that class. `None` for a generic method's own variables,
/// a variable of a class around the declaring one, or a receiver given raw or with wildcards.
fn kept_return(context: &Context, site: Node) -> Option<Type> {
    let resolver = &context.resolver;
    let call = resolver.resolve_call(site)?;
    let object = site.child_by_field_name("object")?;
    let receiver = resolver.printing().type_of(object)?;
    let declaring = resolver.index.get(&call.declaring)?;
    let returns = &call.method.generic_returns;
    let own = |name: &String| declaring.type_parameters.iter().any(|(parameter, _)| parameter == name);
    if call.raw
        || receiver.has_wildcard()
        || !field_declared_plain(context, object)
        || !variables(returns).iter().all(own)
    {
        return None;
    }
    let given = if declaring.type_parameters.is_empty() {
        Vec::new()
    } else {
        resolver.index.arguments_as(&receiver, &call.declaring)?
    };
    let exact = given.len() == declaring.type_parameters.len() && !given.iter().any(Type::has_wildcard);
    let map: Bindings = declaring
        .type_parameters
        .iter()
        .map(|(name, _)| name.clone())
        .zip(given)
        .collect();
    exact.then(|| returns.substitute(&map))
}

/// For a field read, whether its declaration in this file has no wildcard: the engine reads a field's `? extends X` as
/// `X`, where javac captures it. A field declared elsewhere counts as plain only outside generic scopes.
fn field_declared_plain(context: &Context, object: Node) -> bool {
    let name = match object.kind() {
        "identifier" => object,
        "field_access"
            if object
                .child_by_field_name("object")
                .is_some_and(|owner| owner.kind() == "this") =>
        {
            match object.child_by_field_name("field") {
                Some(field) => field,
                None => return false,
            }
        }
        _ => return true,
    };
    let text = context.text(name);
    if !matches!(
        context.resolver.binding(name, text),
        Some(crate::java::types::expr::Binding::Field(..))
    ) {
        return true;
    }
    let mut declared = Vec::new();
    crate::engine::source::walk(context.file.tree.root_node(), |node| {
        if node.kind() == "field_declaration"
            && named_children(node).iter().any(|part| {
                part.kind() == "variable_declarator"
                    && part
                        .child_by_field_name("name")
                        .is_some_and(|named| context.text(named) == text)
            })
        {
            declared.push(
                node.child_by_field_name("type")
                    .is_some_and(|kind| !context.text(kind).contains('?')),
            );
        }
    });
    if declared.is_empty() {
        !generic_scope(object)
    } else {
        declared.iter().all(|plain| *plain)
    }
}

/// The type with its type variables kept matches the one read with bounds everywhere outside those variables.
fn agrees(kept: &Type, bounded: &Type) -> bool {
    match (kept, bounded) {
        (Type::Variable(_), _) => true,
        (Type::Class(a, first), Type::Class(b, second)) => {
            a == b && first.len() == second.len() && first.iter().zip(second).all(|(x, y)| agrees(x, y))
        }
        (Type::Array(a), Type::Array(b)) => agrees(a, b),
        _ => kept == bounded,
    }
}

fn variables(kind: &Type) -> Vec<String> {
    match kind {
        Type::Variable(name) => vec![name.clone()],
        Type::Class(_, arguments) => arguments.iter().flat_map(variables).collect(),
        Type::Array(element) | Type::Bounded(_, element) => variables(element),
        _ => Vec::new(),
    }
}

fn variable(kind: &Type) -> bool {
    kind.contains(&|part| matches!(part, Type::Variable(_)))
}
/// Whether a class or method around the node declares type parameters: the engine reads their uses as their bounds,
/// where javac keeps the variable.
pub(super) fn generic_scope(node: Node) -> bool {
    std::iter::successors(crate::engine::source::parent(node), |at| {
        crate::engine::source::parent(*at)
    })
    .any(|at| children(at).into_iter().any(|part| part.kind() == "type_parameters"))
}

/// Whether the engine infers a generic call's type arguments as javac does: each from the arguments, all of one type.
fn inferred_from_arguments(context: &Context, call: Node, method: &Method) -> bool {
    if method.type_parameters.is_empty() {
        return true;
    }
    let from_parameters = method
        .type_parameters
        .iter()
        .all(|variable| method.generic_parameters.iter().any(|kind| mentions(kind, variable)));
    let kinds: Vec<Option<Type>> = arguments(call)
        .into_iter()
        .map(|argument| context.resolver.type_of(argument))
        .collect();
    from_parameters && kinds.iter().all(|kind| kind.is_some() && *kind == kinds[0])
}

/// `addThrows`: ` throws Exception` (or `Throwable`) on the method, unless it already throws a supertype.
pub(super) fn add_throws(context: &Context, method: Node, body: Node, exception: &str, fix: Fix) -> Fix {
    let listed: Vec<Node> = children(method)
        .into_iter()
        .find(|part| part.kind() == "throws")
        .map(named_children)
        .unwrap_or_default();
    let full = format!("java.lang.{exception}");
    if listed.iter().any(|kind| {
        context
            .resolver
            .type_node(*kind)
            .is_some_and(|kind| context.resolver.index.is_subtype(&full, &kind.name()))
    }) {
        return fix;
    }
    match listed.last() {
        None => fix.insert(body.start_byte(), format!(" throws {exception}")),
        Some(last) => fix.insert(last.end_byte(), format!(", {exception}")),
    }
}
