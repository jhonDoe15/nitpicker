//! `filled-keys.mts`: whether a lookup searches a collection this file fills, and never with a joined key.
use super::key_shapes::composite_parts;
use crate::typescript::rules::security_values::{defs, is_function_node, member_name, resolve_constant, variable_of};
use crate::typescript::rules::support::changed_uses::is_handed_on;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const FILLING_METHODS: [&str; 2] = ["set", "add"];

const MAX_DEPTH: usize = 3;

fn every(root: Node) -> Vec<Node> {
    let mut nodes = vec![root];
    let mut index = 0;
    while index < nodes.len() {
        let children = nodes[index].children();
        nodes.extend(children);
        index += 1;
    }
    nodes
}

/// The values written to the variable an identifier names, and the function it declares.
fn sources_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Vec<Node<'s>> {
    let Some(symbol) = variable_of(scopes, node).filter(|_| node.is("Identifier")) else {
        return Vec::new();
    };
    let written = scopes
        .references(symbol)
        .into_iter()
        .filter(|reference| reference.write)
        .filter_map(|reference| {
            let parent = reference.identifier.parent()?;
            parent.node("right").or_else(|| parent.node("init"))
        });
    let declared = defs(scopes, node)
        .into_iter()
        .filter(|definition| definition.kind == DefKind::FunctionName)
        .map(|definition| definition.node);
    let initial = defs(scopes, node).into_iter().filter_map(|definition| {
        definition
            .node
            .node("init")
            .filter(|_| definition.node.is("VariableDeclarator"))
    });
    written.chain(declared).chain(initial).collect()
}

fn holds_joined_text<'s>(scopes: &Scopes<'_, 's>, value: Node<'s>, depth: usize) -> bool {
    let Some(resolved) = resolve_constant(scopes, Some(value)) else {
        return false;
    };
    every(resolved).into_iter().any(|node| {
        composite_parts(scopes, node).is_some()
            || (depth < MAX_DEPTH
                && sources_of(scopes, node)
                    .into_iter()
                    .any(|source| holds_joined_text(scopes, source, depth + 1)))
    })
}

/// Whether a key calls a function this file does not define.
fn calls_elsewhere<'s>(scopes: &Scopes<'_, 's>, key: Node<'s>) -> bool {
    let Some(resolved) = resolve_constant(scopes, Some(key)) else {
        return false;
    };
    every(resolved)
        .into_iter()
        .filter(|node| node.is("CallExpression"))
        .any(|call| {
            !call
                .node("callee")
                .is_some_and(|callee| sources_of(scopes, callee).into_iter().any(is_function_node))
        })
}

fn constructor_contents<'s>(scopes: &Scopes<'_, 's>, collection: Node<'s>) -> Option<Vec<Node<'s>>> {
    let definition = defs(scopes, collection)
        .into_iter()
        .next()
        .filter(|definition| definition.kind == DefKind::Variable)?;
    let constant = definition
        .node
        .parent()
        .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    let init = definition
        .node
        .node("init")
        .filter(|init| constant && init.is("NewExpression"))?;
    Some(init.nodes("arguments").into_iter().take(1).collect())
}

fn filled_key(identifier: Node) -> Option<Node> {
    let member = identifier
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(identifier))?;
    member_name(member).filter(|name| FILLING_METHODS.contains(&name.as_ref()))?;
    let call = member.parent().filter(|call| call.is("CallExpression"))?;
    call.nodes("arguments").first().copied()
}

pub fn filled_without_joined_keys<'s>(scopes: &Scopes<'_, 's>, collection: Node<'s>) -> bool {
    if !collection.is("Identifier") {
        return false;
    }
    let (Some(symbol), Some(mut values)) = (
        variable_of(scopes, collection),
        constructor_contents(scopes, collection),
    ) else {
        return false;
    };
    let contents = values.len();
    values.extend(
        scopes
            .references(symbol)
            .into_iter()
            .filter_map(|reference| filled_key(reference.identifier)),
    );
    !is_handed_on(scopes, collection)
        && !values.is_empty()
        && !values.iter().any(|value| holds_joined_text(scopes, *value, 0))
        && !values.iter().skip(contents).any(|key| calls_elsewhere(scopes, *key))
}
