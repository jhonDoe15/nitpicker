//! `utc-date-texts.mts`: the UTC calendar date of the current instant, cut out of `toISOString()`.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};

const CUTS: [&str; 3] = ["slice", "substring", "substr"];
const DATE_LENGTH: f64 = 10.0;

/// The name and receiver of a call of a plain method.
fn method_call(node: Node) -> Option<(String, Node, Node)> {
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    Some((property.name()?.into_owned(), node, callee.node("object")?))
}

fn literal_value(node: Option<Node>) -> Value {
    node.filter(|node| node.is("Literal"))
        .map_or(Value::Null, |node| node.get("value"))
}

fn is_date_now_call(node: Option<Node>) -> bool {
    let Some((name, call, receiver)) = node.and_then(method_call) else {
        return false;
    };
    name == "now"
        && receiver.is("Identifier")
        && receiver.name().as_deref() == Some("Date")
        && call.list("arguments").is_empty()
}

fn is_current_instant(node: Node) -> bool {
    let date = node.is("NewExpression")
        && node
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Date"));
    let arguments = node.list("arguments");
    date && (arguments.is_empty() || (arguments.len() == 1 && is_date_now_call(arguments[0])))
}

/// `/^set(?:UTC|Time$)/u`
fn is_instant_setter(name: &str) -> bool {
    name.starts_with("setUTC") || name == "setTime"
}

fn is_local_now<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    if !node.is("Identifier") {
        return is_current_instant(node);
    }
    let Some(name) = node.name() else { return false };
    let Some(variable) = env.scopes.variable_by_name(&name, node.start()) else {
        return false;
    };
    let mut definitions = env.scopes.defs(variable);
    let (Some(definition), true) = (definitions.pop(), definitions.is_empty()) else {
        return false;
    };
    if definition.kind != DefKind::Variable {
        return false;
    }
    let constant = definition
        .node
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .as_deref()
        == Some("const");
    let init = definition.node.node("init");
    let own_id = definition.node.node("id") == Some(definition.name);
    let setter = env.scopes.references(variable).into_iter().any(|reference| {
        let member = reference
            .identifier
            .parent()
            .filter(|member| member.is("MemberExpression"));
        member
            .and_then(|member| member.node("property"))
            .is_some_and(|property| {
                property.is("Identifier") && property.name().is_some_and(|name| is_instant_setter(&name))
            })
    });
    constant && own_id && init.is_some_and(is_current_instant) && !setter
}

fn is_iso_text_of_now<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    method_call(node).is_some_and(|(name, _, receiver)| name == "toISOString" && is_local_now(env, receiver))
}

fn is_cut_to_date<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    let Some((name, _, receiver)) = method_call(node) else {
        return false;
    };
    let arguments = node.list("arguments");
    CUTS.contains(&name.as_str())
        && arguments.len() == 2
        && literal_value(arguments[0]) == Value::Number(0.0)
        && literal_value(arguments[1]) == Value::Number(DATE_LENGTH)
        && is_iso_text_of_now(env, receiver)
}

fn is_split_at_time<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    let Some((name, call, receiver)) = method_call(node) else {
        return false;
    };
    let first = call.list("arguments").first().copied().flatten();
    let literal = first.filter(|first| first.is("Literal") && matches!(first.get("value"), Value::Text(..)));
    name == "split"
        && literal.is_some_and(|literal| literal.text("value").as_deref() == Some("T"))
        && is_iso_text_of_now(env, receiver)
}

/// `isUtcToday`: whether a node is the UTC calendar date of the current instant, cut out of `toISOString()`.
pub fn is_utc_today<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    if node.is("CallExpression") {
        return is_cut_to_date(env, node);
    }
    node.is("MemberExpression")
        && node.flag("computed")
        && literal_value(node.node("property")) == Value::Number(0.0)
        && node.node("object").is_some_and(|object| is_split_at_time(env, object))
}
