//! `short-lists.mts`: a list written out in the file, or a few items cut from one.
pub mod growth;
mod passed;
mod stated;
mod ways;

use super::super::runs::{eslint_references, number_value, returned_expression};
use super::read_only::{field_name_of, is_assignment_target};
use crate::typescript::rules::repeated_runs::{called_member, member_name, some_node, unwrapped};
use crate::typescript::rules::repeated_work::first_def;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use growth::grows;
use passed::is_passed_short;
use std::collections::HashSet;

const FEW_ITEMS: f64 = 100.0;
const KEEPING_LENGTH: &[&str] = &["entries", "filter", "map", "reverse", "toReversed", "toSorted"];
const OBJECT_LISTS: &[&str] = &["entries", "keys", "values"];

fn is_grown<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> bool {
    let Some(symbol) = variable_of(scopes, identifier) else {
        return false;
    };
    eslint_references(scopes, symbol).into_iter().any(|reference| {
        let used = reference.identifier;
        let holder = used
            .parent()
            .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(used));
        grows(used) || holder.is_some_and(grows)
    })
}

fn is_literal_list(value: Node) -> bool {
    !value.list("elements").is_empty()
        && value
            .list("elements")
            .iter()
            .all(|element| element.is_some_and(|element| !element.is("SpreadElement")))
}

fn held_value<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Option<Node<'v>> {
    let value = unwrapped(node);
    if !value.is("Identifier") || is_grown(scopes, value) {
        return None;
    }
    let definition = first_def(scopes, value).filter(|definition| definition.kind == DefKind::Variable)?;
    let constant = definition
        .node
        .parent()
        .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"))
        && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    constant.then(|| definition.node.node("init")).flatten()
}

fn written_object<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Option<Vec<Node<'v>>> {
    let value = unwrapped(held_value(scopes, node)?);
    let properties = value.is("ObjectExpression").then(|| value.nodes("properties"))?;
    (!properties.is_empty() && properties.iter().all(|property| property.is("Property"))).then_some(properties)
}

fn is_enum<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let definition = node.is("Identifier").then(|| first_def(scopes, node)).flatten();
    definition.is_some_and(|definition| definition.node.is("TSEnumDeclaration"))
}

fn declares_field(element: Node, field: &str) -> bool {
    let Some(key) = element.node("key").filter(|_| element.is("PropertyDefinition")) else {
        return false;
    };
    let private = key.is("PrivateIdentifier");
    let name = key.name().unwrap_or_default();
    let named = if private {
        format!("#{name}") == field
    } else {
        key.is("Identifier") && name == field
    };
    named && (private || element.flag("readonly") || element.text("accessibility").as_deref() == Some("private"))
}

fn field_value(member: Node) -> Option<Node> {
    let field = field_name_of(member)?;
    let body = member.ancestors().find(|ancestor| ancestor.is("ClassBody"))?;
    let value = body
        .nodes("body")
        .into_iter()
        .find(|element| declares_field(*element, &field))?
        .node("value")?;
    let changed = some_node(body, &mut |node| {
        node.is("MemberExpression")
            && node
                .node("object")
                .is_some_and(|object| unwrapped(object).is("ThisExpression"))
            && field_name_of(node).as_deref() == Some(field.as_str())
            && (is_assignment_target(node) || grows(node))
    });
    (!changed).then_some(value)
}

fn member_part<'v>(scopes: &Scopes<'_, 'v>, member: Node<'v>) -> Option<Node<'v>> {
    let object = member.node("object")?;
    if unwrapped(object).is("ThisExpression") {
        return field_value(member);
    }
    let name = member_name(member)?;
    let property = written_object(scopes, object)?.into_iter().find(|property| {
        property
            .node("key")
            .is_some_and(|key| key.is("Identifier") && key.name().as_deref() == Some(name.as_str()))
    })?;
    property.node("value")
}

fn has_literal_bounds(call: Node) -> bool {
    let bounds: Vec<Option<f64>> = call.list("arguments").into_iter().map(number_value).collect();
    match bounds.as_slice() {
        [Some(first)] => *first < 0.0,
        [Some(_), Some(_), ..] => true,
        _ => false,
    }
}

fn has_literal_length(node: Option<Node>) -> bool {
    let properties = node
        .filter(|node| node.is("ObjectExpression"))
        .map(|node| node.nodes("properties"))
        .unwrap_or_default();
    properties.into_iter().any(|property| {
        property.is("Property")
            && property
                .node("key")
                .is_some_and(|key| key.is("Identifier") && key.name().as_deref() == Some("length"))
            && number_value(property.node("value")).is_some_and(|length| length <= FEW_ITEMS)
    })
}

fn memo_part(call: Node) -> Option<Node> {
    let callee = unwrapped(call.node("callee")?);
    let name = if callee.is("Identifier") {
        callee.name().map(|name| name.into_owned())
    } else {
        member_name(callee)
    };
    if name.as_deref() != Some("useMemo") {
        return None;
    }
    returned_expression(call.list("arguments").first().copied().flatten())
}

fn call_parts<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Option<Vec<Node<'v>>> {
    let method = called_member(call).and_then(member_name);
    let (Some(callee), Some(method)) = (called_member(call), method) else {
        return memo_part(call).map(|made| vec![made]);
    };
    if method == "slice" && has_literal_bounds(call) {
        return Some(Vec::new());
    }
    let object = unwrapped(callee.node("object")?);
    let argument = call.list("arguments").first().copied().flatten();
    let global = object.is("Identifier").then(|| object.name()).flatten();
    match global.as_deref() {
        Some("Array") => {
            (method == "from" && call.list("arguments").len() == 1 && has_literal_length(argument)).then(Vec::new)
        }
        Some("Object") => {
            let listed = OBJECT_LISTS.contains(&method.as_str())
                && argument
                    .is_some_and(|argument| is_enum(scopes, argument) || written_object(scopes, argument).is_some());
            listed.then(Vec::new)
        }
        _ if KEEPING_LENGTH.contains(&method.as_str()) => Some(vec![object]),
        _ => memo_part(call).map(|made| vec![made]),
    }
}

/// The values that must all be written out for this one to be, or `None` when it is not.
fn parts_of<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Option<Vec<Node<'v>>> {
    match node.kind() {
        "ArrayExpression" => is_literal_list(node).then(Vec::new),
        "Identifier" => held_value(scopes, node).map(|held| vec![held]),
        "MemberExpression" => member_part(scopes, node).map(|part| vec![part]),
        "ConditionalExpression" => Some(vec![node.node("consequent")?, node.node("alternate")?]),
        "CallExpression" => call_parts(scopes, node),
        _ => None,
    }
}

/// `isShortList`.
pub fn is_short_list<'v>(module: &Module<'_, '_, 'v>, node: Node<'v>) -> bool {
    let mut queue = vec![node];
    let mut seen = HashSet::new();
    let mut next = 0;
    while next < queue.len() {
        let value = unwrapped(queue[next]);
        next += 1;
        if seen.insert((value.start(), value.end())) {
            match parts_of(module, value) {
                Some(parts) => queue.extend(parts),
                None if !is_passed_short(*module, value) => return false,
                None => {}
            }
        }
    }
    true
}
