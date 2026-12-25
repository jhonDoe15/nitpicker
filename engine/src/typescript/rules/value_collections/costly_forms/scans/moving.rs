//! `moving.mts`: whether what is searched for, or what it is searched by, changes while the search repeats.
use super::super::lookup::read_only::is_assignment_target;
use super::super::matches::comparison::Comparison;
use super::super::runs::{eslint_references, references_name};
use super::fixed::repeats;
use crate::typescript::rules::repeated_runs::{called_member, member_name, outer_of, some_node, unwrapped};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const TAKING: &[&str] = &["next", "pop", "shift"];
const POSITIONS: &[&str] = &["findIndex", "findLastIndex", "indexOf"];
const POLLING: &[&str] = &["WhileStatement", "DoWhileStatement"];

pub struct Search<'v, 'm> {
    pub node: Node<'v>,
    pub boundary: Node<'v>,
    pub list: Node<'v>,
    pub method: &'m str,
}

fn takes(node: Node) -> bool {
    let callee = node.is("CallExpression").then(|| called_member(node)).flatten();
    callee.and_then(member_name).is_some_and(|name| TAKING.contains(&name.as_str()))
}

fn writes_key(around: Node, keys: &[String]) -> bool {
    let names: Vec<&str> = keys.iter().filter_map(|key| key.rsplit('.').find(|part| !part.ends_with(')'))).collect();
    some_node(around, &mut |node| member_name(node).is_some_and(|name| names.contains(&name.as_str())) && is_assignment_target(node))
}

fn awaits(node: Node) -> bool {
    node.is("AwaitExpression")
}

fn changes_each_turn<'v>(scopes: &Scopes<'_, 'v>, turns: Node<'v>, value: Node<'v>) -> bool {
    some_node(value, &mut |child| {
        let Some(symbol) = child.is("Identifier").then(|| variable_of(scopes, child)).flatten() else { return false };
        let definitions = scopes.defs(symbol);
        definitions.iter().any(|definition| turns.contains(definition.name))
            || (!definitions.is_empty() && eslint_references(scopes, symbol).iter().any(|reference| reference.write && turns.contains(reference.identifier)))
    })
}

fn polls<'v>(scopes: &Scopes<'_, 'v>, nearest: Node<'v>, search: &Search<'v, '_>, compared: &[Node<'v>]) -> bool {
    POLLING.contains(&nearest.kind())
        && !unwrapped(search.list).is("Identifier")
        && some_node(nearest, &mut awaits)
        && !compared.iter().any(|value| changes_each_turn(scopes, nearest, *value))
}

fn held_in(node: Node) -> Option<String> {
    let declarator = outer_of(node).parent().filter(|parent| parent.is("VariableDeclarator"))?;
    declarator.node("id").filter(|id| id.is("Identifier")).and_then(|id| id.name()).map(|name| name.into_owned())
}

fn root_name(list: Node) -> Option<String> {
    let mut root = unwrapped(list);
    while root.is("MemberExpression") {
        root = unwrapped(root.node("object")?);
    }
    root.is("Identifier").then(|| root.name()).flatten().map(|name| name.into_owned())
}

fn position_waited_on(nearest: Node, search: &Search) -> bool {
    if !POSITIONS.contains(&search.method) {
        return false;
    }
    let names: Vec<String> = [held_in(search.node), root_name(search.list)].into_iter().flatten().collect();
    some_node(nearest, &mut |child| awaits(child) && (child.contains(search.node) || names.iter().any(|name| references_name(child, name))))
}

/// `movesMeanwhile`.
pub fn moves_meanwhile<'v>(scopes: &Scopes<'_, 'v>, search: &Search<'v, '_>, comparison: &Comparison<'v>) -> bool {
    if comparison.compared.iter().any(|value| some_node(*value, &mut takes)) {
        return true;
    }
    let loops: Vec<Node> = search.node.ancestors().filter(|ancestor| !ancestor.contains(search.boundary) && repeats(*ancestor)).collect();
    let (Some(nearest), Some(outermost)) = (loops.first(), loops.last()) else { return false };
    writes_key(*outermost, &comparison.keys) || polls(scopes, *nearest, search, &comparison.compared) || position_waited_on(*nearest, search)
}
