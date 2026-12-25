//! `derived-values/connect-props.mts`: the props a `mapState` of `connect` makes anew on every call.
use super::fresh_values::{function_of, plain_expression, returned_expressions};
use crate::typescript::rules::react::memo_props::fallbacks::{fresh_stored, is_empty_literal};
use crate::typescript::rules::react::variable_scope::variable_scope_block;
use crate::typescript::rules::react::{name_of, string_of};
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};

pub struct ConnectedProp<'s> {
    pub value: Node<'s>,
    pub prop: String,
    pub what: String,
}

fn is_redux_connect(scopes: &Scopes, callee: Node) -> bool {
    if !callee.is("Identifier") || variable_of(scopes, callee).is_none() {
        return false;
    }
    let Some(definition) = defs(scopes, callee)
        .into_iter()
        .next()
        .filter(|definition| definition.kind == DefKind::ImportBinding)
    else {
        return false;
    };
    let declaration = definition.node.parent().filter(|parent| parent.is("ImportDeclaration"));
    declaration
        .and_then(|declaration| declaration.node("source"))
        .and_then(string_of)
        .as_deref()
        == Some("react-redux")
        && definition.node.is("ImportSpecifier")
        && name_of(definition.node.node("imported")).as_deref() == Some("connect")
}

fn is_nothing(node: Node) -> bool {
    let plain = plain_expression(node);
    (plain.is("Literal") && plain.is_null_value())
        || (plain.is("Identifier") && plain.name().as_deref() == Some("undefined"))
}

fn key_name(property: Node) -> Option<String> {
    if property.flag("computed") {
        return None;
    }
    let key = property.node("key")?;
    if key.is("Identifier") {
        return name_of(Some(key));
    }
    string_of(key)
}

fn is_off(node: Node) -> bool {
    node.is("Literal") && node.get("value") == Value::Bool(false)
}

fn compares_itself(options: Node) -> bool {
    let plain = plain_expression(options);
    !plain.is("ObjectExpression")
        || plain.nodes("properties").into_iter().any(|property| {
            let name = key_name(property);
            !property.is("Property")
                || name.as_deref() == Some("areStatePropsEqual")
                || (name.as_deref() == Some("pure") && property.node("value").is_some_and(is_off))
        })
}

fn keeps_state_props(arguments: &[Option<Node>]) -> bool {
    let argument = |index: usize| {
        arguments
            .get(index)
            .copied()
            .flatten()
            .filter(|argument| !is_nothing(*argument))
    };
    argument(2).is_some() || argument(3).is_some_and(compares_itself)
}

fn own_constant<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>, owner: Node<'s>) -> Node<'s> {
    if !node.is("Identifier") || variable_of(scopes, node).is_none() {
        return node;
    }
    let definitions = defs(scopes, node);
    let [definition] = definitions.as_slice() else {
        return node;
    };
    let own = variable_scope_block(definition) == Some(owner)
        && definition.kind == DefKind::Variable
        && definition.node.parent().and_then(|list| list.text("kind")).as_deref() == Some("const")
        && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    definition.node.node("init").filter(|_| own).unwrap_or(node)
}

fn fresh_property<'s>(
    scopes: &Scopes<'_, 's>,
    property: Node<'s>,
    owner: Node<'s>,
    guarded: bool,
) -> Option<ConnectedProp<'s>> {
    if !property.is("Property") || property.text("kind").as_deref() != Some("init") || property.flag("method") {
        return None;
    }
    let prop = key_name(property)?;
    let value = own_constant(scopes, property.node("value")?, owner);
    let what = fresh_stored(scopes, value).filter(|_| !(guarded && is_empty_literal(value)))?;
    Some(ConnectedProp { value, prop, what })
}

fn sides_of(node: Node) -> Vec<Node> {
    let plain = plain_expression(node);
    let names = match plain.kind() {
        "ConditionalExpression" => ["consequent", "alternate"],
        "LogicalExpression" => ["left", "right"],
        _ => return vec![plain],
    };
    names
        .into_iter()
        .filter_map(|name| plain.node(name))
        .flat_map(sides_of)
        .collect()
}

fn picked_props<'s>(scopes: &Scopes<'_, 's>, picker: Node<'s>, is_factory: bool) -> Vec<ConnectedProp<'s>> {
    let mut found = Vec::new();
    let returned = returned_expressions(picker);
    let several = returned.len() > 1;
    for expression in returned {
        let sides = sides_of(expression);
        let guarded = several || sides.len() > 1;
        for side in sides {
            if let Some(made) = function_of(scopes, side).filter(|_| is_factory) {
                found.extend(picked_props(scopes, made, false));
                continue;
            }
            let object = own_constant(scopes, side, picker);
            if object.is("ObjectExpression") {
                found.extend(
                    object
                        .nodes("properties")
                        .into_iter()
                        .filter_map(|property| fresh_property(scopes, property, picker, guarded)),
                );
            }
        }
    }
    found
}

/// `connectedProps`.
pub fn connected_props<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Vec<ConnectedProp<'s>> {
    let arguments = call.list("arguments");
    let Some(map_state) = arguments.first().copied().flatten() else {
        return Vec::new();
    };
    let connect = call
        .node("callee")
        .is_some_and(|callee| is_redux_connect(scopes, callee));
    if !connect || keeps_state_props(&arguments) {
        return Vec::new();
    }
    function_of(scopes, map_state)
        .map(|picker| picked_props(scopes, picker, true))
        .unwrap_or_default()
}
