//! The places `ImmutableChecker` checks an `@ImmutableTypeParameter` is given an immutable type: `extends` and
//! `implements` clauses, `new`, calls and method references, and the functional interface of lambdas and method
//! references. Lambdas and method references of `@Immutable` interfaces must not capture mutable state.
use super::super::super::Context;
use super::super::safety::{Violation, plus, thread_safe};
use super::super::vars::formal_bound;
use super::super::written::{Argument, Written, argument_of, written};
use super::NAME;
use super::scope::{container_parameters, type_or_super_immutable};
use crate::engine::source::{children, named_children};
use crate::java::types::model::Type;
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

/// `checkInstantiation`: each `@ImmutableTypeParameter` of the class given an immutable type.
fn instantiation(context: &Context, class: &str, given: &[Argument]) -> Violation {
    let info = context.resolver.index.get(class)?;
    for (at, ((parameter, _), argument)) in info.type_parameters.iter().zip(given).enumerate() {
        if !info.immutable_parameters.contains(parameter) {
            continue;
        }
        let kind = match argument {
            Argument::Is(kind) | Argument::Extends(kind) => kind.clone(),
            Argument::Open(_) => formal_bound(context, class, at),
        };
        if let Some(why) = thread_safe(context, true, &[], &kind, &mut Vec::new()) {
            return Some(plus(why, format!("instantiation of '{parameter}' is mutable")));
        }
    }
    None
}

fn report(context: &Context, at: usize, why: Violation) {
    if let Some(why) = why {
        context.report_always(NAME, at, &why.join(", "));
    }
}

/// The class and type arguments a written type gives; `None` when the engine cannot read it.
fn written_class(context: &Context, node: Node) -> Option<(String, Vec<Argument>)> {
    match written(context, node)? {
        Written::Class(name, given, _) => Some((name, given.unwrap_or_default())),
        _ => None,
    }
}

/// The scope type variables of a type the resolver gives are read in.
fn scope_of(context: &Context, node: Node) -> String {
    enclosing_type(context.file, context.resolver.scope, node).unwrap_or_default()
}

/// Whether the class has an `@ImmutableTypeParameter`.
fn has_marked(context: &Context, class: &str) -> bool {
    context
        .resolver
        .index
        .get(class)
        .is_some_and(|info| !info.immutable_parameters.is_empty())
}

/// `checkClassTreeInstantiation`: the `implements` clause, then the `extends` clause, reported at the class.
pub fn clauses(context: &Context, class: Node) {
    let at = super::super::classes::keyword(class);
    let mut written_types: Vec<Node> = Vec::new();
    match class.kind() {
        "object_creation_expression" => written_types.extend(class.child_by_field_name("type")),
        "enum_constant" => {}
        _ => {
            for field in ["interfaces", "extends_interfaces"] {
                if let Some(list) = class
                    .child_by_field_name(field)
                    .or_else(|| children(class).into_iter().find(|part| part.kind() == field))
                {
                    let types = children(list)
                        .into_iter()
                        .find(|part| part.kind() == "type_list")
                        .map_or_default(named_children);
                    written_types.extend(types.into_iter().filter(|part| !part.kind().ends_with("comment")));
                }
            }
            written_types.extend(class.child_by_field_name("superclass").and_then(|clause| {
                named_children(clause)
                    .into_iter()
                    .find(|part| !part.kind().ends_with("comment"))
            }));
        }
    }
    for kind in written_types {
        let Some((name, given)) = written_class(context, kind) else {
            hand_back_if(context, class, true);
            continue;
        };
        if !has_marked(context, &name) {
            continue;
        }
        if diamond(kind) {
            match super::infer::diamond_arguments(context, class, &name) {
                Some(given) => report(context, at, instantiation(context, &name, &given)),
                None => context.hand_back(NAME, class),
            }
            continue;
        }
        report(context, at, instantiation(context, &name, &given));
    }
}

pub(super) fn diamond(kind: Node) -> bool {
    kind.kind() == "generic_type"
        && children(kind)
            .into_iter()
            .find(|part| part.kind() == "type_arguments")
            .is_some_and(|list| named_children(list).is_empty())
}

fn hand_back_if(context: &Context, node: Node, unsure: bool) {
    if unsure {
        context.hand_back(NAME, node);
    }
}

/// `matchNewClass` without its anonymous class: a generic constructor and the created class's type arguments.
pub fn creation(context: &Context, node: Node) {
    let Some(written_type) = node.child_by_field_name("type") else {
        return;
    };
    let simple = context
        .text(written_type)
        .split('<')
        .next()
        .unwrap_or_default()
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    if !context.resolver.index.immutable_uses().contains(&simple) {
        return;
    }
    match context.resolver.resolve_constructor(node) {
        Some(call) if !call.method.detail.immutable_type_parameters.is_empty() => return context.hand_back(NAME, node),
        None => return context.hand_back(NAME, node),
        _ => {}
    }
    if super::super::classes::scan_root(node).kind() == "class_body" {
        return clauses(context, node);
    }
    let Some((name, given)) = written_class(context, written_type) else {
        return context.hand_back(NAME, node);
    };
    if !has_marked(context, &name) {
        return;
    }
    let given = if diamond(written_type) {
        let Some(given) = super::infer::diamond_arguments(context, node, &name) else {
            return context.hand_back(NAME, node);
        };
        given
    } else {
        given
    };
    report(
        context,
        super::super::super::parts::new_keyword(node),
        instantiation(context, &name, &given),
    );
}

/// `matchMethodInvocation`: the type arguments of a generic method with an `@ImmutableTypeParameter`.
pub fn invocation(context: &Context, node: Node) {
    let index = context.resolver.index;
    let named = node
        .child_by_field_name("name")
        .map(|name| context.text(name).to_string());
    let Some(arguments) = node.child_by_field_name("arguments") else {
        return;
    };
    if node.kind() == "explicit_constructor_invocation" {
        let Some(class) = enclosing_type(context.file, context.resolver.scope, node) else {
            return;
        };
        if index
            .immutable_uses()
            .contains(super::super::super::hierarchy::simple_name(&class))
            || index
                .get(&class)
                .and_then(|info| info.superclass.as_deref())
                .is_some_and(|above| {
                    index
                        .immutable_uses()
                        .contains(super::super::super::hierarchy::simple_name(above))
                })
        {
            context.hand_back(NAME, node);
        }
        return;
    }
    let Some(name) = named.filter(|name| index.immutable_uses().contains(name)) else {
        return;
    };
    let Some(call) = context.resolver.resolve_call(node) else {
        return context.hand_back(NAME, node);
    };
    let marked = &call.method.detail.immutable_type_parameters;
    if marked.is_empty() || call.method.name != name {
        return;
    }
    let Some(bound) = super::infer::call_arguments(context, &call.method, node) else {
        return context.hand_back(NAME, node);
    };
    for (at, parameter) in call.method.type_parameters.iter().enumerate() {
        if !marked.contains(&(at as u8)) {
            continue;
        }
        let Some(kind) = bound.get(parameter) else {
            return context.hand_back(NAME, node);
        };
        if let Some(why) = thread_safe(context, true, &[], kind, &mut Vec::new()) {
            return report(
                context,
                arguments.start_byte(),
                Some(plus(why, format!("instantiation of '{parameter}' is mutable"))),
            );
        }
    }
}

/// The functional interface a lambda or method reference implements, and its type arguments as javac gives the
/// lambda's type: a wildcard stands for its bound.
fn function(context: &Context, node: Node) -> Option<(String, Vec<Argument>)> {
    let target = if node.kind() == "lambda_expression" {
        context.resolver.lambda_target(node)
    } else {
        context.resolver.expected(node)
    }?;
    let Type::Class(name, given) = &target else { return None };
    if context.resolver.index.get(name)?.immutable_parameters.is_empty() {
        return Some((name.clone(), Vec::new()));
    }
    let scope = scope_of(context, node);
    let mut arguments = Vec::new();
    for part in given {
        let kind = match part {
            Type::Bounded(_, bound) => (**bound).clone(),
            Type::Wildcard => {
                arguments.push(Argument::Open("?".to_string()));
                continue;
            }
            Type::Null => return None,
            other => other.clone(),
        };
        if kind.open() && !matches!(kind, Type::Variable(_)) {
            return None;
        }
        arguments.push(argument_of(context, &kind, &scope, Some(node)));
    }
    Some((name.clone(), arguments))
}

/// `matchLambdaExpression`.
pub fn lambda(context: &Context, node: Node) {
    let Some((name, given)) = function(context, node) else {
        hand_back_if(context, node, context.resolver.index.immutable_interface());
        return;
    };
    let cast = crate::engine::source::parent(node).filter(|holder| holder.kind() == "cast_expression");
    let intersection = cast.filter(|cast| children(*cast).iter().any(|part| part.kind() == "&"));
    let marked =
        |part: &Node| written_class(context, *part).is_none_or(|(class, _)| type_or_super_immutable(context, &class));
    if intersection.is_some_and(|cast| {
        named_children(cast)
            .iter()
            .filter(|part| part.kind() != "lambda_expression")
            .any(marked)
    }) {
        return context.hand_back(NAME, node);
    }
    report(context, node.start_byte(), instantiation(context, &name, &given));
    if type_or_super_immutable(context, &name) {
        super::closed::closed_types(context, node, &name, &[]);
    }
}

/// `matchMemberReference`.
pub fn reference(context: &Context, node: Node) {
    let index = context.resolver.index;
    let name = children(node)
        .last()
        .map_or_default(|last| context.text(*last).to_string());
    let first = children(node)
        .first()
        .map_or_default(|first| context.text(*first).to_string());
    if index.immutable_uses().contains(&name)
        || name == "new"
            && index.immutable_uses().contains(
                first
                    .split('<')
                    .next()
                    .unwrap_or_default()
                    .rsplit('.')
                    .next()
                    .unwrap_or_default(),
            )
    {
        return context.hand_back(NAME, node);
    }
    let Some((function_name, given)) = function(context, node) else {
        hand_back_if(context, node, index.immutable_interface());
        return;
    };
    report(
        context,
        node.start_byte(),
        instantiation(context, &function_name, &given),
    );
    if !type_or_super_immutable(context, &function_name) {
        return;
    }
    if children(node).first().is_some_and(|first| first.kind() == "array_type") {
        return context.hand_back(NAME, node);
    }
    let Some((owner, value)) = context.resolver.reference_owner(node) else {
        return context.hand_back(NAME, node);
    };
    if !value || name == "new" {
        return;
    }
    let containers = match referenced_class(context, node, &owner) {
        Some(class) => container_parameters(context, &class),
        None => return context.hand_back(NAME, node),
    };
    let scope = scope_of(context, node);
    let receiver = receiver_type(context, node)
        .unwrap_or_else(|| super::super::written::from_type_at(context, &owner, &scope, Some(node)));
    if let Some(why) = thread_safe(context, true, &containers, &receiver, &mut Vec::new()) {
        let simple = super::super::super::hierarchy::simple_name(&function_name).to_string();
        let message = format!(
            "This method reference implements @Immutable interface {simple}, but {}",
            why.join(", ")
        );
        context.report_always(NAME, node.start_byte(), &message);
    }
}

/// The class that declares the method a reference names.
fn referenced_class(context: &Context, node: Node, owner: &Type) -> Option<String> {
    let (taken, _) = context
        .resolver
        .expected(node)
        .and_then(|target| context.resolver.function_type(&target))?;
    let _ = owner;
    context
        .resolver
        .reference_method(node, &taken)
        .map(|(_, declaring, _, _)| declaring.name.clone())
}

/// The written type of a variable a method reference is taken on.
fn receiver_type(context: &Context, node: Node) -> Option<Written> {
    let first = *children(node).first()?;
    super::closed::variable_type(context, first)
}
