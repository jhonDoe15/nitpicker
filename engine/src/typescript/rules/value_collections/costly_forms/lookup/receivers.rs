//! `sources.mts`: where a searched list comes from, when nothing changes it.
use super::super::matches::lodash::reads_as_lodash_list;
use super::super::runs::{eslint_references, method_call_on};
use super::field::{field_source, this_field};
use super::read_only::{is_assignment_target, is_hook_dependency, is_read_only_use};
use super::written::is_short_list;
use crate::typescript::rules::repeated_runs::{member_name, outer_of, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, text_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

pub const MUTATORS: &[&str] = &[
    "copyWithin",
    "fill",
    "pop",
    "push",
    "reverse",
    "shift",
    "sort",
    "splice",
    "unshift",
];
pub const KEEPING_METHODS: &[&str] = &[
    "at",
    "concat",
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "forEach",
    "get",
    "has",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "reduce",
    "reduceRight",
    "slice",
    "some",
    "values",
];
const OBJECT_READS: &[&str] = &["entries", "keys", "values"];

pub struct Source<'v> {
    pub boundary: Node<'v>,
    pub name: String,
}

pub fn is_mutation(node: Node) -> bool {
    let Some(method) = method_call_on(node) else {
        return false;
    };
    if method.call.is_some() {
        return method.name.as_deref().is_some_and(|name| MUTATORS.contains(&name));
    }
    method.member.is_some_and(is_assignment_target)
}

fn declaration_of<'v>(definition: &Def<'v>) -> Option<Node<'v>> {
    match definition.kind {
        DefKind::Variable => definition.node.parent(),
        DefKind::Parameter => Some(definition.node),
        _ => None,
    }
}

fn variable_boundary<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<Node<'v>> {
    let symbol = variable_of(scopes, identifier)?;
    let definition = first_def(scopes, identifier)?;
    let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    let changed = eslint_references(scopes, symbol)
        .iter()
        .filter(|reference| !names.contains(&reference.identifier))
        .any(|reference| {
            reference.write
                || is_mutation(reference.identifier)
                || !(is_read_only_use(reference.identifier) || reads_as_lodash_list(scopes, reference.identifier))
        });
    if changed { None } else { declaration_of(&definition) }
}

fn object_read(call: Node) -> Option<String> {
    let callee = call
        .is("CallExpression")
        .then(|| call.node("callee"))
        .flatten()
        .map(unwrapped)?;
    let object = callee.is("MemberExpression").then(|| callee.node("object")).flatten()?;
    if !object.is("Identifier") || object.name().as_deref() != Some("Object") {
        return None;
    }
    member_name(callee).filter(|name| OBJECT_READS.contains(&name.as_str()))
}

fn hands_over(node: Node) -> bool {
    let outer = outer_of(node);
    let Some(parent) = outer.parent() else { return false };
    match parent.kind() {
        "CallExpression" | "NewExpression" => parent.node("callee") != Some(outer) && object_read(parent).is_none(),
        "ArrayExpression" => !is_hook_dependency(parent) && hands_over(parent),
        "ObjectExpression" => hands_over(parent),
        "Property" => parent.node("value") == Some(outer) && hands_over(parent),
        "VariableDeclarator" => {
            parent.node("init") == Some(outer) && parent.node("id").is_some_and(|id| id.is("Identifier"))
        }
        "AssignmentExpression" => parent.node("right") == Some(outer),
        _ => false,
    }
}

fn step_above(node: Node) -> Option<(Node, Option<String>)> {
    let outer = outer_of(node);
    let parent = outer
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(outer))?;
    Some((parent, member_name(parent)))
}

pub fn is_callee(node: Node) -> bool {
    let outer = outer_of(node);
    outer
        .parent()
        .is_some_and(|parent| parent.is("CallExpression") && parent.node("callee") == Some(outer))
}

fn writes_below(node: Node) -> bool {
    let Some((member, name)) = step_above(node) else {
        return false;
    };
    if is_assignment_target(member) {
        return true;
    }
    if is_callee(member) {
        return !KEEPING_METHODS.contains(&name.unwrap_or_default().as_str());
    }
    writes_below(member)
}

/// How far the reference follows the path: the node reached, and the names left.
fn stepped<'v, 'p>(reference: Node<'v>, path: &'p [String]) -> (Node<'v>, &'p [String]) {
    let mut node = reference;
    for (at, name) in path.iter().enumerate() {
        match step_above(node) {
            Some((member, step)) if step.as_ref() == Some(name) => node = member,
            _ => return (node, &path[at..]),
        }
    }
    (node, &[])
}

/// The other name the value goes by, from a destructuring or a shallow copy.
fn alias_of<'v, 'p>(reference: Node<'v>, path: &'p [String]) -> Option<(Node<'v>, &'p [String])> {
    let outer = outer_of(reference);
    let parent = outer.parent()?;
    if parent.is("VariableDeclarator") && parent.node("init") == Some(outer) {
        let pattern = parent.node("id").filter(|id| id.is("ObjectPattern"))?;
        let (name, rest) = path.split_first()?;
        let property = pattern.nodes("properties").into_iter().find(|property| {
            property.is("Property")
                && property
                    .node("key")
                    .is_some_and(|key| key.is("Identifier") && key.name().as_deref() == Some(name.as_str()))
        })?;
        return Some((property.node("value")?, rest));
    }
    let holder = parent
        .is("SpreadElement")
        .then(|| parent.parent())
        .flatten()
        .filter(|holder| holder.is("ObjectExpression"))?;
    let declarator = holder
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator"))?;
    Some((declarator.node("id")?, path))
}

fn changes_path<'v>(scopes: &Scopes<'_, 'v>, reference: Node<'v>, path: &[String]) -> bool {
    let mut queue = vec![(reference, path)];
    let mut next = 0;
    while next < queue.len() {
        let (held, rest) = queue[next];
        next += 1;
        if changes_through(scopes, held, rest) {
            return true;
        }
        let (node, left) = stepped(held, rest);
        let Some((alias, left)) = alias_of(node, left).filter(|(alias, _)| alias.is("Identifier")) else {
            continue;
        };
        let Some(symbol) = variable_of(scopes, alias) else {
            continue;
        };
        let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
        queue.extend(
            eslint_references(scopes, symbol)
                .into_iter()
                .filter(|reference| !reference.write && !names.contains(&reference.identifier))
                .map(|reference| (reference.identifier, left)),
        );
    }
    false
}

fn changes_through<'v>(scopes: &Scopes<'_, 'v>, reference: Node<'v>, path: &[String]) -> bool {
    if path.is_empty() && reads_as_lodash_list(scopes, reference) {
        return false;
    }
    let mut node = reference;
    for name in path {
        match step_above(node) {
            None => return hands_over(node),
            Some((member, step)) if step.as_ref() != Some(name) => {
                return if is_assignment_target(member) {
                    step.is_none()
                } else {
                    is_callee(member)
                };
            }
            Some((member, _)) if is_assignment_target(member) => return true,
            Some((member, _)) => node = member,
        }
    }
    hands_over(node) || writes_below(node)
}

fn path_of(node: Node) -> Option<(Node, Vec<String>)> {
    let value = unwrapped(node);
    if value.is("Identifier") {
        return Some((value, Vec::new()));
    }
    if !value.is("MemberExpression") {
        return None;
    }
    let (root, mut path) = path_of(value.node("object")?)?;
    path.push(member_name(value)?);
    Some((root, path))
}

/// `unchangedBoundary`.
pub fn unchanged_boundary<'v>(module: &Module<'_, '_, 'v>, node: Node<'v>) -> Option<Node<'v>> {
    let (root, path) = path_of(node)?;
    if is_short_list(module, node) {
        return None;
    }
    let symbol = variable_of(module, root)?;
    let names: Vec<Node> = module.defs(symbol).iter().map(|definition| definition.name).collect();
    let changed = eslint_references(module, symbol)
        .iter()
        .filter(|reference| !names.contains(&reference.identifier))
        .any(|reference| reference.write || changes_path(module, reference.identifier, &path));
    if changed {
        None
    } else {
        declaration_of(&first_def(module, root)?)
    }
}

fn values_of(node: Node) -> Option<Node> {
    if node.is("CallExpression") {
        return object_read(node)
            .filter(|name| name == "values")
            .and_then(|_| node.list("arguments").first().copied().flatten());
    }
    let elements = node.is("ArrayExpression").then(|| node.list("elements"))?;
    let [Some(only)] = elements.as_slice() else { return None };
    let call = unwrapped(only.is("SpreadElement").then(|| only.node("argument")).flatten()?);
    let callee = unwrapped(
        (call.is("CallExpression") && call.list("arguments").is_empty())
            .then(|| call.node("callee"))
            .flatten()?,
    );
    (member_name(callee).as_deref() == Some("values"))
        .then(|| callee.node("object"))
        .flatten()
}

fn fallback_of(node: Node) -> Option<Node> {
    if !node.is("LogicalExpression") || node.text("operator").as_deref() == Some("&&") {
        return None;
    }
    let right = unwrapped(node.node("right")?);
    (right.is("ArrayExpression") && right.list("elements").is_empty())
        .then(|| node.node("left"))
        .flatten()
}

/// `sourceOf`: the code that holds the list's declaration and the name the message gives it.
pub fn source_of<'v>(module: &Module<'_, '_, 'v>, text: &str, receiver: Node<'v>) -> Option<Source<'v>> {
    if is_short_list(module, receiver) {
        return None;
    }
    let written = text_of(text, receiver);
    let name = if receiver.is("LogicalExpression") {
        format!("({written})")
    } else {
        written.to_string()
    };
    let boundary = if receiver.is("Identifier") {
        variable_boundary(module, receiver)
    } else if receiver.is("MemberExpression") && this_field(receiver).is_some() {
        field_source(module, receiver)
    } else {
        unchanged_boundary(
            module,
            fallback_of(receiver)
                .or_else(|| values_of(receiver))
                .unwrap_or(receiver),
        )
    }?;
    Some(Source { boundary, name })
}
