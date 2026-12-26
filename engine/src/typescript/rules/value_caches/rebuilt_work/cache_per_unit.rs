//! `no-cache-per-inner-unit`: a cache created on every pass of a loop although nothing it is built from depends on the
//! pass.
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::{Repeat, innermost_repeat};
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;
use std::collections::HashSet;

const RULE: &str = "no-cache-per-inner-unit";
const MESSAGE: &str = "This cache is created again on every pass of the loop although nothing it is built from depends on the element of the pass, so each pass starts empty and works out the same answers again. Create it once before the loop (or once per enclosing unit, such as the file or the run) and share it across the passes.";
const CACHE_SUFFIXES: &[&str] = &["Cache", "Caches", "Memo", "Memoizer", "Shared"];

fn with_self(node: Node) -> impl Iterator<Item = Node> {
    std::iter::once(node).chain(node.subtree())
}

fn identifier_names(node: Node) -> Vec<String> {
    with_self(node)
        .filter(|inner| {
            inner.is("Identifier")
                && !inner.parent().is_some_and(|parent| {
                    parent.is("MemberExpression") && parent.node("property") == Some(*inner) && !parent.flag("computed")
                })
        })
        .filter_map(|inner| inner.name().map(Cow::into_owned))
        .collect()
}

fn changed_in(node: Node) -> Vec<Node> {
    with_self(node)
        .filter_map(|inner| match inner.kind() {
            "VariableDeclarator" => inner.node("id"),
            "AssignmentExpression" => inner.node("left"),
            "UpdateExpression" => inner.node("argument"),
            _ => None,
        })
        .collect()
}

fn pass_names(repeat: &Repeat) -> HashSet<String> {
    let node = repeat.node;
    let mut heads = changed_in(node);
    if node.is("ForOfStatement") || node.is("ForInStatement") {
        heads.extend(node.node("left"));
    } else if node.is("ArrowFunctionExpression") || node.is("FunctionExpression") {
        heads.extend(node.nodes("params"));
    }
    heads.into_iter().flat_map(identifier_names).collect()
}

fn depends_on_pass(arguments: &[Node], names: &HashSet<String>) -> bool {
    arguments.iter().any(|argument| {
        with_self(*argument).any(|inner| matches!(inner.kind(), "CallExpression" | "NewExpression" | "AwaitExpression"))
            || identifier_names(*argument).iter().any(|name| names.contains(name))
    })
}

fn escapes(identifier: Node) -> bool {
    !identifier
        .parent()
        .is_some_and(|parent| parent.is("MemberExpression") && parent.node("object") == Some(identifier))
}

fn bound_cache(node: Node) -> Option<Node> {
    let name = name_of(node.node("callee")).unwrap_or_else(|| "undefined".to_string());
    let named = CACHE_SUFFIXES.iter().any(|suffix| name.ends_with(suffix)) && !node.list("arguments").is_empty();
    let parent = node.parent()?;
    (named && parent.is("VariableDeclarator") && parent.node("id").is_some_and(|id| id.is("Identifier")))
        .then_some(parent)
}

fn per_pass(scopes: &Scopes, node: Node) -> bool {
    let Some(declarator) = bound_cache(node) else {
        return false;
    };
    let Some(repeat) = innermost_repeat(node).filter(|repeat| repeat.node.contains(node)) else {
        return false;
    };
    let arguments = node.nodes("arguments");
    if depends_on_pass(&arguments, &pass_names(&repeat)) {
        return false;
    }
    let Some(id) = declarator.node("id") else { return false };
    let Some(symbol) = scopes.variable_named(id) else {
        return true;
    };
    !scopes
        .references_with_types(symbol)
        .iter()
        .any(|reference| reference.identifier != id && escapes(reference.identifier))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let found: Vec<Node> = view
        .nodes()
        .filter(|node| node.is("NewExpression") && per_pass(scopes, *node))
        .collect();
    for node in found {
        context.report_range(RULE, node.start(), Some(node.end()), MESSAGE.to_string());
    }
}
