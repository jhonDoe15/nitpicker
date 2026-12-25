//! `keys/helper-filters.mts`: a filter that a function of the project returns.
use super::{Conditions, Passed, Tables, condition_facts};
use crate::typescript::rules::queries::in_memory::rows::returned_expression;
use crate::typescript::rules::security_values::{is_function_node, static_key, string_value, unwrapped};
use crate::typescript::rules::support::declared::{Module, declaration_of};
use crate::typescript::rules::support::view::Node;

const MAX_HELPERS: usize = 4;

fn without_default(node: Node) -> Node {
    node.node("left").filter(|_| node.is("AssignmentPattern")).unwrap_or(node)
}

fn properties_of<'s>(node: Node<'s>, kind: &str) -> Vec<Node<'s>> {
    let properties = if node.is(kind) { node.nodes("properties") } else { Vec::new() };
    properties.into_iter().filter(|property| property.is("Property")).collect()
}

fn identifier_name(node: Node) -> Option<String> {
    node.name().filter(|_| node.is("Identifier")).map(|name| name.into_owned())
}

/// `bindingsOf`: the names that a parameter declares, each with the part of the argument it stands for.
fn bindings_of<'s>(parameter: Node, value: Node<'s>) -> Vec<(String, Node<'s>)> {
    if let Some(name) = identifier_name(parameter) {
        return vec![(name, value)];
    }
    let given = properties_of(unwrapped(value), "ObjectExpression");
    let declared = properties_of(parameter, "ObjectPattern").into_iter();
    let bindings = declared.filter_map(|property| {
        let found = given.iter().find(|other| static_key(**other) == static_key(property))?;
        Some((identifier_name(without_default(property.node("value")?))?, found.node("value")?))
    });
    bindings.collect()
}

/// `passedValue`.
fn passed_value<'s>(tables: &Tables<'_, '_, 's>, node: Node<'s>) -> Passed {
    let target = tables.resolved(node);
    let column = if string_value(Some(target)).is_none() { tables.column_of(Some(target)) } else { None };
    Passed { label: tables.source(node).unwrap_or_default(), column, value: tables.is_value(Some(target)), texts: tables.value_texts(Some(target)) }
}

/// `helperPart`: the conditions of what a function of the project returns, when returning it is all the function does.
pub fn helper_facts<'s>(tables: &Tables<'_, '_, 's>, call: Node<'s>) -> Option<Conditions> {
    let module = tables.module.filter(|_| tables.depth < MAX_HELPERS)?;
    let arguments = call.nodes("arguments");
    let mut found = None;
    declaration_of(module, unwrapped(call.node("callee")?), &mut |declared| {
        let Some(place) = declared.place() else { return };
        let Some(helper) = declared.called().filter(|helper| is_function_node(*helper)) else { return };
        let Some(returned) = returned_expression(helper) else { return };
        let given = helper.nodes("params").into_iter().map(without_default).zip(arguments.iter().copied());
        let bindings = given.flat_map(|(parameter, value)| bindings_of(parameter, value));
        let inside = Tables {
            module: Some(place),
            passed: bindings.map(|(name, value)| (name, passed_value(tables, value))).collect(),
            depth: tables.depth + 1,
            wanted: tables.wanted.clone(),
            known: tables.known.clone(),
        };
        found = Some(condition_facts(&inside, Some(returned)));
    });
    found
}
