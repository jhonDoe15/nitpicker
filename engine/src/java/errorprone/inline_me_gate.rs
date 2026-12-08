//! The precondition of `InlineMeInliner`. Error Prone 2.50.0's `Inliner` matches method invocations (explicit
//! `this(...)` and `super(...)` calls among them), `new` expressions and method references, and reports only when the
//! symbol they resolve to carries an annotation whose simple name is `InlineMe`; a reference to a static method never
//! reports. The gate holds when such a tree in the file resolves to a method or constructor with that annotation, or
//! when a tree that spells the name of one does not resolve. A constructor without `this(...)` or `super(...)`, and a
//! class without a constructor, call the superclass constructor that javac picks for `super()`.
use super::Context;
use super::may_report::has_word;
use super::returns::referenced;
use crate::engine::source::{children, walk};
use crate::java::types::expr::Call;
use crate::java::types::model::Method;
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

fn inline_me(method: &Method) -> bool {
    method.detail.annotations.iter().any(|name| name == "InlineMe" || name.ends_with(".InlineMe"))
}

/// A use the engine resolved holds when its method has the annotation; one it could not resolve holds.
fn of_call(call: Option<Call>) -> bool {
    call.is_none_or(|call| inline_me(&call.method))
}

/// Every method the reference may stand for; a static one never reports.
fn of_reference(context: &Context, node: Node) -> bool {
    let parts = children(node);
    let (Some(qualifier), Some(last)) = (parts.first().copied(), parts.last().copied()) else { return true };
    let index = context.resolver.index;
    let Some(target) = context.resolver.type_of(node) else { return true };
    let Some((_, function)) = index.functional_method(&target.name()) else { return true };
    let name = if last.kind() == "new" { "<init>" } else { context.text(last) };
    let candidates = referenced(context, qualifier, name, function.parameters.len());
    candidates.is_empty() || candidates.iter().any(|(_, method)| !method.is_static && inline_me(method))
}

/// The superclass constructor the `super()` javac writes into a class without a constructor calls: any constructor
/// of the superclass that takes no argument, or only varargs, holds; an unknown superclass holds.
fn default_super(context: &Context, body: Node) -> bool {
    let index = context.resolver.index;
    let Some(own) = enclosing_type(context.file, context.resolver.scope, body) else { return true };
    let Some(info) = index.get(&own) else { return true };
    let Some(above) = info.superclass.as_deref() else { return false };
    let Some(above) = index.get(above) else { return true };
    above.methods.iter().any(|method| method.name == "<init>" && (method.parameters.is_empty() || method.varargs) && inline_me(method))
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
        if matches!(here.kind(), "class_declaration" | "enum_declaration" | "record_declaration") {
            return Some(here);
        }
        at = here.parent();
    }
    None
}

/// The last part of a written type, without type arguments or annotations.
fn last_part(written: &str) -> String {
    let bare = written.split('<').next().unwrap_or_default();
    bare.rsplit('.').next().unwrap_or_default().split_whitespace().last().unwrap_or_default().to_string()
}

/// The simple name of the class whose constructor a constructor use calls, as the file spells it.
fn created(context: &Context, node: Node) -> Option<String> {
    let own = || declaration(node).and_then(|class| class.child_by_field_name("name")).map(|name| context.text(name).to_string());
    let above = || {
        let class = declaration(node)?;
        let extends = class.child_by_field_name("superclass")?;
        children(extends).into_iter().filter(|part| part.is_named()).last().map(|kind| last_part(context.text(kind)))
    };
    match node.kind() {
        "object_creation_expression" => node.child_by_field_name("type").map(|kind| last_part(context.text(kind))),
        "method_reference" => children(node).first().map(|qualifier| last_part(context.text(*qualifier))),
        "explicit_constructor_invocation" if node.child_by_field_name("constructor").is_some_and(|word| word.kind() == "this") => own(),
        "enum_constant" => own(),
        _ => above(),
    }
}

/// Whether the use spells the name of some `@InlineMe` method or constructor; other uses need no resolving.
fn spelled(context: &Context, node: Node, names: &std::collections::HashSet<String>) -> bool {
    let named = |word: Node| names.contains(context.text(word));
    let constructor = || created(context, node).is_none_or(|class| names.contains(&class));
    match node.kind() {
        "method_invocation" => node.child_by_field_name("name").is_some_and(named),
        "method_reference" => children(node).last().is_some_and(|last| if last.kind() == "new" { constructor() } else { named(*last) }),
        "explicit_constructor_invocation" | "object_creation_expression" | "enum_constant" | "constructor_declaration" | "class_body" => constructor(),
        _ => false,
    }
}

fn holds_at(context: &Context, node: Node) -> bool {
    let resolver = context.resolver;
    match node.kind() {
        "method_invocation" => of_call(resolver.resolve_call(node)),
        "explicit_constructor_invocation" => of_call(resolver.resolve_delegation(node)),
        "object_creation_expression" => of_call(resolver.resolve_constructor(node)),
        "enum_constant" => of_call(resolver.resolve_enum_constant(node)),
        "method_reference" => of_reference(context, node),
        "constructor_declaration" => {
            let in_class = node.parent().and_then(|body| body.parent()).is_some_and(|class| class.kind() == "class_declaration");
            let body = node.child_by_field_name("body");
            in_class && body.is_some_and(|body| !starts_with_delegation(body)) && of_call(resolver.resolve_implicit_super(node))
        }
        "class_body" => {
            let class = node.parent().filter(|class| class.kind() == "class_declaration");
            let declares = children(node).iter().any(|member| member.kind() == "constructor_declaration");
            class.is_some_and(|class| class.child_by_field_name("superclass").is_some()) && !declares && default_super(context, node)
        }
        _ => false,
    }
}

/// Whether `InlineMeInliner` may report in the file.
pub fn inlined(context: &Context) -> bool {
    let index = context.resolver.index;
    if index.manifest_paths {
        return true;
    }
    let names = index.inline_me_names();
    let text = context.file.text.as_str();
    if names.is_empty() {
        return false;
    }
    if text.contains("\\u") {
        return true;
    }
    if !names.iter().any(|name| has_word(text, name)) {
        return false;
    }
    if context.file.tree.root_node().has_error() {
        return true;
    }
    let mut found = false;
    walk(context.file.tree.root_node(), |node| {
        found = found || (spelled(context, node, names) && holds_at(context, node));
    });
    found
}

