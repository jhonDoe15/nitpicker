//! `moving.mts`: whether what is searched for, or what it is searched by, changes while the search repeats.
use super::super::matches::comparison::Comparison;
use super::super::runs::eslint_references;
use super::fixed::repeats;
use super::key_writes::{Walked, writes_key};
use crate::typescript::rules::repeated_runs::{called_member, member_name, outer_of, some_node, unwrapped};
use crate::typescript::rules::repeated_work::reads_name;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const TAKING: &[&str] = &["next", "pop", "shift"];
const POSITIONS: &[&str] = &["findIndex", "findLastIndex", "indexOf"];
const POLLING: &[&str] = &["DoWhileStatement", "ForStatement", "WhileStatement"];

pub struct Search<'v, 'm> {
    pub node: Node<'v>,
    pub boundary: Node<'v>,
    pub list: Node<'v>,
    pub method: &'m str,
}

fn takes<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>, around: Option<Node<'v>>) -> bool {
    let callee = node.is("CallExpression").then(|| called_member(node)).flatten();
    let Some(callee) = callee.filter(|callee| member_name(*callee).is_some_and(|name| TAKING.contains(&name.as_str())))
    else {
        return false;
    };
    let inside = around
        .zip(callee.node("object"))
        .is_some_and(|(around, object)| declared_within(scopes, around, object));
    !inside
}

fn declared_within<'v>(scopes: &Scopes<'_, 'v>, around: Node<'v>, value: Node<'v>) -> bool {
    some_node(value, &mut |child| {
        let symbol = child.is("Identifier").then(|| variable_of(scopes, child)).flatten();
        symbol.is_some_and(|symbol| {
            scopes
                .defs(symbol)
                .iter()
                .any(|definition| around.contains(definition.name))
        })
    })
}

fn awaits(node: Node) -> bool {
    node.is("AwaitExpression")
}

fn changes_each_turn<'v>(scopes: &Scopes<'_, 'v>, turns: Node<'v>, value: Node<'v>) -> bool {
    some_node(value, &mut |child| {
        let Some(symbol) = child.is("Identifier").then(|| variable_of(scopes, child)).flatten() else {
            return false;
        };
        let definitions = scopes.defs(symbol);
        definitions.iter().any(|definition| turns.contains(definition.name))
            || (!definitions.is_empty()
                && eslint_references(scopes, symbol)
                    .iter()
                    .any(|reference| reference.write && turns.contains(reference.identifier)))
    })
}

fn polls<'v>(scopes: &Scopes<'_, 'v>, nearest: Node<'v>, search: &Search<'v, '_>, compared: &[Node<'v>]) -> bool {
    POLLING.contains(&nearest.kind())
        && !unwrapped(search.list).is("Identifier")
        && some_node(nearest, &mut awaits)
        && !compared.iter().any(|value| changes_each_turn(scopes, nearest, *value))
}

fn held_in(node: Node) -> Option<String> {
    let declarator = outer_of(node)
        .parent()
        .filter(|parent| parent.is("VariableDeclarator"))?;
    declarator
        .node("id")
        .filter(|id| id.is("Identifier"))
        .and_then(|id| id.name())
        .map(Cow::into_owned)
}

fn root_name(list: Node) -> Option<String> {
    let mut root = unwrapped(list);
    while root.is("MemberExpression") {
        root = unwrapped(root.node("object")?);
    }
    root.is("Identifier")
        .then(|| root.name())
        .flatten()
        .map(Cow::into_owned)
}

fn position_waited_on(nearest: Node, search: &Search) -> bool {
    if !POSITIONS.contains(&search.method) {
        return false;
    }
    let names: Vec<String> = [held_in(search.node), root_name(search.list)]
        .into_iter()
        .flatten()
        .collect();
    some_node(nearest, &mut |child| {
        awaits(child) && (child.contains(search.node) || names.iter().any(|name| reads_name(child, name)))
    })
}

/// `movesMeanwhile`.
pub fn moves_meanwhile<'v>(
    scopes: &Scopes<'_, 'v>,
    text: &str,
    search: &Search<'v, '_>,
    comparison: &Comparison<'v>,
) -> bool {
    let loops: Vec<Node> = search
        .node
        .ancestors()
        .filter(|ancestor| !ancestor.contains(search.boundary) && repeats(*ancestor))
        .collect();
    let outermost = loops.last().copied();
    if comparison
        .compared
        .iter()
        .any(|value| some_node(*value, &mut |node| takes(scopes, node, outermost)))
    {
        return true;
    }
    let (Some(nearest), Some(outermost)) = (loops.first(), outermost) else {
        return false;
    };
    let walked = Walked {
        text,
        node: search.node,
        list: search.list,
    };
    writes_key(scopes, outermost, &walked, &comparison.keys)
        || polls(scopes, *nearest, search, &comparison.compared)
        || position_waited_on(*nearest, search)
}
