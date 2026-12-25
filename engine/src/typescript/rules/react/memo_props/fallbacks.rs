//! `derived-values/fallbacks.mts`: which `??`, `||` and `? :` sides give a new value that the code can reach.
use crate::typescript::rules::react::stores::fresh_values::{fresh_value, plain_expression, returned_expressions};
use crate::typescript::rules::react::variable_scope::variable_scope_block;
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

/// `isEmptyLiteral`.
pub fn is_empty_literal(node: Node) -> bool {
    let plain = plain_expression(node);
    (plain.is("ArrayExpression") && plain.list("elements").is_empty())
        || (plain.is("ObjectExpression") && plain.nodes("properties").is_empty())
}

fn is_written(node: Node) -> bool {
    node.is("Literal") || (node.is("TemplateLiteral") && node.nodes("expressions").is_empty())
}

fn definition_of<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Def<'s>> {
    variable_of(scopes, identifier)?;
    defs(scopes, identifier).into_iter().next()
}

fn local_value<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    variable_of(scopes, identifier)?;
    let definitions = defs(scopes, identifier);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let constant = definition.kind == DefKind::Variable
        && definition.node.parent().and_then(|list| list.text("kind")).as_deref() == Some("const");
    definition.node.node("init").filter(|_| constant)
}

fn is_fixed_name<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> bool {
    let Some(definition) = definition_of(scopes, identifier) else {
        return true;
    };
    definition.kind == DefKind::ImportBinding
        || variable_scope_block(&definition).is_none_or(|block| block.is("Program"))
        || local_value(scopes, identifier).is_some_and(|init| is_written(plain_expression(init)))
}

fn is_changing_key<'s>(scopes: &Scopes<'_, 's>, key: Node<'s>) -> bool {
    let plain = plain_expression(key);
    if plain.is("MemberExpression") {
        return plain
            .node("object")
            .is_some_and(|object| is_changing_key(scopes, object));
    }
    if plain.is("Identifier") {
        return !is_fixed_name(scopes, plain);
    }
    !is_written(plain)
}

fn property_name(member: Node) -> Option<String> {
    let property = member
        .node("property")
        .filter(|property| member.is("MemberExpression") && property.is("Identifier"))?;
    property.name().map(Cow::into_owned)
}

fn is_get_by_key<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> bool {
    let callee = call.node("callee").map(plain_expression);
    callee.and_then(property_name).as_deref() == Some("get")
        && call
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .is_some_and(|key| is_changing_key(scopes, key))
}

fn looks_up<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>, seen: &mut Vec<Node<'s>>) -> bool {
    let plain = plain_expression(node);
    if seen.contains(&plain) {
        return false;
    }
    seen.push(plain);
    let next = match plain.kind() {
        "MemberExpression" => {
            if plain.flag("computed") && plain.node("property").is_some_and(|key| is_changing_key(scopes, key)) {
                return true;
            }
            plain.node("object")
        }
        "CallExpression" => return is_get_by_key(scopes, plain),
        "LogicalExpression" => plain.node("right"),
        "Identifier" => local_value(scopes, plain),
        _ => None,
    };
    next.is_some_and(|next| looks_up(scopes, next, seen))
}

fn is_lookup_by_key<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    looks_up(scopes, node, &mut Vec::new())
}

fn is_hook_call(call: Node) -> bool {
    let Some(callee) = call
        .node("callee")
        .map(plain_expression)
        .filter(|_| call.is("CallExpression"))
    else {
        return false;
    };
    let name = if callee.is("Identifier") {
        callee.name().map(Cow::into_owned)
    } else {
        property_name(callee)
    };
    name.as_deref()
        .and_then(|name| name.strip_prefix("use"))
        .is_some_and(|rest| rest.chars().next().is_none_or(|first| first.is_ascii_uppercase()))
}

fn hook_sources<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Vec<Node<'s>> {
    let sides: Vec<Option<Node>> = match node.kind() {
        "MemberExpression" => vec![node.node("object")],
        "CallExpression" => vec![
            node.node("callee")
                .filter(|callee| callee.is("MemberExpression"))
                .and_then(|callee| callee.node("object")),
        ],
        "LogicalExpression" | "BinaryExpression" => vec![node.node("left"), node.node("right")],
        "UnaryExpression" => vec![node.node("argument")],
        "Identifier" => vec![
            definition_of(scopes, node)
                .filter(|definition| definition.kind == DefKind::Variable)
                .and_then(|definition| definition.node.node("init")),
        ],
        _ => Vec::new(),
    };
    sides.into_iter().flatten().collect()
}

fn is_from_hook<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    let mut pending = vec![node];
    let mut seen: Vec<Node> = Vec::new();
    while let Some(current) = pending.pop() {
        let plain = plain_expression(current);
        if seen.contains(&plain) {
            continue;
        }
        seen.push(plain);
        if is_hook_call(plain) {
            return true;
        }
        pending.extend(hook_sources(scopes, plain));
    }
    false
}

fn is_loading_guard<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    is_from_hook(scopes, node) && !is_lookup_by_key(scopes, node)
}

fn is_fallback(plain: Node) -> bool {
    plain.is("LogicalExpression") && plain.text("operator").as_deref() != Some("&&")
}

/// `propBranches`.
pub fn prop_branches<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Vec<Node<'s>> {
    let plain = plain_expression(node);
    if plain.is("ConditionalExpression") {
        let guard = plain.node("test").is_some_and(|test| is_loading_guard(scopes, test));
        let sides = ["consequent", "alternate"]
            .into_iter()
            .filter_map(|side| plain.node(side))
            .flat_map(|side| prop_branches(scopes, side));
        return sides.filter(|side| !(guard && is_empty_literal(*side))).collect();
    }
    if !is_fallback(plain) {
        return vec![plain];
    }
    let left = plain.node("left");
    let right = plain
        .node("right")
        .filter(|_| !left.is_some_and(|left| is_loading_guard(scopes, left)));
    left.into_iter()
        .chain(right)
        .flat_map(|side| prop_branches(scopes, side))
        .collect()
}

fn selected_branches<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Vec<Node<'s>> {
    let plain = plain_expression(node);
    let sides: Vec<Node> = if plain.is("ConditionalExpression") {
        ["consequent", "alternate"]
            .into_iter()
            .filter_map(|side| plain.node(side))
            .filter(|side| !is_empty_literal(*side))
            .collect()
    } else if is_fallback(plain) {
        let left = plain.node("left");
        let right = plain
            .node("right")
            .filter(|_| left.is_some_and(|left| is_lookup_by_key(scopes, left)));
        left.into_iter().chain(right).collect()
    } else {
        return vec![plain];
    };
    sides
        .into_iter()
        .flat_map(|side| selected_branches(scopes, side))
        .collect()
}

/// `freshStored`.
pub fn fresh_stored<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<String> {
    selected_branches(scopes, node).into_iter().find_map(fresh_value)
}

/// `freshSelected`.
pub fn fresh_selected<'s>(scopes: &Scopes<'_, 's>, selector: Node<'s>) -> Option<String> {
    let returned = returned_expressions(selector);
    let single = returned.len() == 1;
    returned
        .into_iter()
        .filter(|expression| single || !is_empty_literal(*expression))
        .find_map(|expression| fresh_stored(scopes, expression))
}
