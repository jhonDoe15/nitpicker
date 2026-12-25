//! The uses `Inliner` matches, and the method or constructor each resolves to: calls (`this(...)` and `super(...)`
//! among them), `new`s and method references. A use that spells the name of an `@InlineMe` member but does not
//! resolve is unknown. javac's implicit `super()` and the `new` of an enum constant make Error Prone fail when they
//! reach an `@InlineMe` constructor, so they are unknown too.
use super::super::Context;
use super::super::returns::referenced;
use super::api::{Unknown, marked};
use crate::engine::source::Up;
use crate::engine::source::children;
use crate::java::types::expr::Call;
use crate::java::types::model::Method;
use std::collections::HashSet;
use tree_sitter::Node;

/// What a use resolves to: the declaring class and the member.
pub enum Target {
    Member(String, Method),
    /// A use where Error Prone fails once the member's `@InlineMe` sets a replacement.
    Failing(String, Method),
    /// A method reference that may stand for any of these members, some with an annotation named `InlineMe`.
    Candidates(Vec<(String, Method)>),
    None,
}

fn starts_with_delegation(body: Node) -> bool {
    children(body)
        .into_iter()
        .find(|part| part.is_named() && !part.kind().ends_with("comment"))
        .is_some_and(|first| first.kind() == "explicit_constructor_invocation")
}

/// The class declaration around a node, from the node itself up.
fn declaration(node: Node) -> Option<Node> {
    let mut at = Some(node);
    while let Some(here) = at {
        if matches!(
            here.kind(),
            "class_declaration" | "enum_declaration" | "record_declaration"
        ) {
            return Some(here);
        }
        at = here.up();
    }
    None
}

/// The last part of a written type, without type arguments or annotations.
fn last_part(written: &str) -> String {
    let bare = written.split('<').next().unwrap_or_default();
    bare.rsplit('.')
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .last()
        .unwrap_or_default()
        .to_string()
}

/// The simple name of the class whose constructor a constructor use calls, as the file spells it.
fn created(context: &Context, node: Node) -> Option<String> {
    let own = || {
        declaration(node)
            .and_then(|class| class.child_by_field_name("name"))
            .map(|name| context.text(name).to_string())
    };
    let above = || {
        let class = declaration(node)?;
        let extends = class.child_by_field_name("superclass")?;
        children(extends)
            .into_iter()
            .filter(|part| part.is_named())
            .last()
            .map(|kind| last_part(context.text(kind)))
    };
    match node.kind() {
        "object_creation_expression" => node
            .child_by_field_name("type")
            .map(|kind| last_part(context.text(kind))),
        "method_reference" => children(node)
            .first()
            .map(|qualifier| last_part(context.text(*qualifier))),
        "explicit_constructor_invocation"
            if node
                .child_by_field_name("constructor")
                .is_some_and(|word| word.kind() == "this") =>
        {
            own()
        }
        "enum_constant" => own(),
        _ => above(),
    }
}

/// Whether the use spells the name of some `@InlineMe` method or constructor; other uses need no resolving.
pub fn spelled(context: &Context, node: Node, names: &HashSet<String>) -> bool {
    let named = |word: Node| names.contains(context.text(word));
    let constructor = || created(context, node).is_none_or(|class| names.contains(&class));
    match node.kind() {
        "method_invocation" => node.child_by_field_name("name").is_some_and(named),
        "method_reference" => children(node).last().is_some_and(|last| {
            if last.kind() == "new" {
                constructor()
            } else {
                named(*last)
            }
        }),
        "explicit_constructor_invocation"
        | "object_creation_expression"
        | "enum_constant"
        | "constructor_declaration" => constructor(),
        _ => false,
    }
}

fn of_call(call: Option<Call>) -> Result<Target, Unknown> {
    let call = call.ok_or(Unknown)?;
    Ok(if marked(&call.method) {
        Target::Member(call.declaring, call.method)
    } else {
        Target::None
    })
}

/// A use javac's own trees make, where Error Prone fails on an `@InlineMe` constructor: an implicit `super()`, or an
/// enum constant without arguments, whose `new` has no end position.
fn failing(call: Option<Call>) -> Result<Target, Unknown> {
    Ok(match of_call(call)? {
        Target::Member(class, method) => Target::Failing(class, method),
        other => other,
    })
}

/// The method a method reference stands for, or the candidates when the engine cannot pick one.
fn of_reference(context: &Context, node: Node) -> Result<Target, Unknown> {
    let parts = children(node);
    let (Some(qualifier), Some(last)) = (parts.first().copied(), parts.last().copied()) else {
        return Err(Unknown);
    };
    let target = context.resolver.type_of(node).ok_or(Unknown)?;
    let (_, function) = context
        .resolver
        .index
        .functional_method(&target.name())
        .ok_or(Unknown)?;
    let name = if last.kind() == "new" {
        "<init>"
    } else {
        context.text(last)
    };
    let candidates = referenced(context, qualifier, name, function.parameters.len());
    if candidates.is_empty() {
        return Err(Unknown);
    }
    if !candidates.iter().any(|(_, method)| !method.is_static && marked(method)) {
        return Ok(Target::None);
    }
    Ok(match candidates[..] {
        [(class, method)] => Target::Member(class.name.clone(), method.clone()),
        _ => Target::Candidates(
            candidates
                .iter()
                .map(|(class, method)| (class.name.clone(), (*method).clone()))
                .collect(),
        ),
    })
}

/// The member a use resolves to; `Target::None` for a use Error Prone does not report.
pub fn target(context: &Context, node: Node) -> Result<Target, Unknown> {
    let resolver = context.resolver;
    match node.kind() {
        "method_invocation" => of_call(resolver.resolve_call(node)),
        "explicit_constructor_invocation" => of_call(resolver.resolve_delegation(node)),
        "object_creation_expression"
            if node.child_by_field_name("body").is_some()
                || children(node).iter().any(|part| part.kind() == "class_body") =>
        {
            Ok(Target::None)
        }
        "object_creation_expression" => of_call(resolver.resolve_constructor(node)),
        "enum_constant" if node.child_by_field_name("body").is_some() => Ok(Target::None),
        "enum_constant"
            if node.child_by_field_name("arguments").is_some_and(|list| {
                list.named_children(&mut list.walk())
                    .any(|part| !part.kind().ends_with("comment"))
            }) =>
        {
            of_call(resolver.resolve_enum_constant(node))
        }
        "enum_constant" => failing(resolver.resolve_enum_constant(node)),
        "method_reference" => of_reference(context, node),
        "constructor_declaration" => {
            let in_class = node
                .up()
                .and_then(|body| body.up())
                .is_some_and(|class| class.kind() == "class_declaration");
            let body = node.child_by_field_name("body");
            if in_class && body.is_some_and(|body| !starts_with_delegation(body)) {
                failing(resolver.resolve_implicit_super(node))
            } else {
                Ok(Target::None)
            }
        }
        _ => Ok(Target::None),
    }
}
