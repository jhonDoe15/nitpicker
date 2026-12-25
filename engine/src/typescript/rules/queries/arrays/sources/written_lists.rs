//! `arrays/sources/written-lists.mts`: lists written out as the placeholders of an `IN (...)` text, and the
//! `:...name` parameters TypeORM writes out itself.
use crate::typescript::rules::queries::chains::next_step;
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::queries::in_memory::rows::returned_expression;
use crate::typescript::rules::queries::order::texts::cooked;
use crate::typescript::rules::security_values::{
    call_name, is_function_node, member_name, static_key, string_value, unwrapped,
};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::whole_lists::references_of;
use regex::Regex;
use std::sync::LazyLock;

const CONDITIONS: [&str; 3] = ["where", "andWhere", "orWhere"];

static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\?|\$)(?:::[0-9A-Za-z_]+(?:\[\])?)?$").expect("pattern"));
static OPENS_IN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)in\s*\(\s*$").expect("pattern"));
static SPREAD_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r":\.\.\.([0-9A-Za-z_]+)").expect("pattern"));

fn is_sum(node: Node) -> bool {
    node.is("BinaryExpression") && node.text("operator").as_deref() == Some("+")
}

fn fixed_text(node: Option<Node>) -> Option<String> {
    let target = unwrapped(node?);
    if target.is("TemplateLiteral") {
        return Some(target.nodes("quasis").into_iter().map(cooked).collect());
    }
    if is_sum(target) {
        string_value(target.node("left").map(unwrapped))
    } else {
        string_value(Some(target))
    }
}

fn end_text(node: Option<Node>) -> Option<String> {
    let target = unwrapped(node?);
    if target.is("TemplateLiteral") {
        return target.nodes("quasis").last().copied().map(cooked);
    }
    string_value(if target.is("BinaryExpression") {
        target.node("right").map(unwrapped)
    } else {
        Some(target)
    })
}

fn stands_in_list(node: Node) -> bool {
    let site = outer_of(node);
    let Some(parent) = site.parent() else { return false };
    if parent.is("BinaryExpression") {
        return is_sum(parent)
            && parent.node("right") == Some(site)
            && OPENS_IN.is_match(&end_text(parent.node("left")).unwrap_or_default());
    }
    if !parent.is("TemplateLiteral") {
        return false;
    }
    let Some(index) = parent
        .nodes("expressions")
        .iter()
        .position(|expression| *expression == site)
    else {
        return false;
    };
    let quasis = parent.nodes("quasis");
    let text = |at: usize| quasis.get(at).copied().map(cooked).unwrap_or_default();
    OPENS_IN.is_match(&text(index)) && text(index + 1).trim_start().starts_with(')')
}

fn places_of<'s>(scopes: &Scopes<'_, 's>, joined: Node<'s>) -> Vec<Node<'s>> {
    let site = outer_of(joined);
    let name = site
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator"))
        .and_then(|declarator| declarator.node("id"));
    match name.filter(|name| name.is("Identifier")) {
        Some(name) => references_of(scopes, name)
            .into_iter()
            .map(|reference| reference.identifier)
            .collect(),
        None => vec![site],
    }
}

/// `placeholderList`: the list whose elements `call` turns into the placeholders of an `IN (...)` in a query text.
pub fn placeholder_list<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Option<Node<'s>> {
    let callee = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression") && member_name(*callee).as_deref() == Some("map"))?;
    let callback = call
        .nodes("arguments")
        .first()
        .copied()
        .filter(|callback| is_function_node(*callback))?;
    fixed_text(returned_expression(callback)).filter(|text| PLACEHOLDER.is_match(text))?;
    let joined = next_step(call).filter(|joined| call_name(*joined).as_deref() == Some("join"))?;
    if places_of(scopes, joined).into_iter().any(stands_in_list) {
        callee.node("object")
    } else {
        None
    }
}

/// `namedLists`: the lists that TypeORM writes out for the `:...name` parameters of one condition.
pub fn named_lists(call: Node) -> Vec<Node> {
    let condition = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(member_name);
    if !condition.is_some_and(|name| CONDITIONS.contains(&name.as_str())) {
        return Vec::new();
    }
    let arguments = call.nodes("arguments");
    let Some(text) = fixed_text(arguments.first().copied()) else {
        return Vec::new();
    };
    let Some(values) = arguments
        .get(1)
        .copied()
        .map(unwrapped)
        .filter(|values| values.is("ObjectExpression"))
    else {
        return Vec::new();
    };
    let names: Vec<&str> = SPREAD_NAME
        .captures_iter(&text)
        .filter_map(|found| found.get(1))
        .map(|name| name.as_str())
        .collect();
    let named = |property: &Node| {
        property.is("Property") && static_key(*property).is_some_and(|key| names.contains(&key.as_str()))
    };
    values
        .nodes("properties")
        .into_iter()
        .filter(named)
        .filter_map(|property| property.node("value"))
        .collect()
}
