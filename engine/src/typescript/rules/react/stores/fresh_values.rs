//! `stores/fresh-values.mts`: which expressions are a new value on every evaluation.
use crate::typescript::rules::react::{const_function_of, own_nodes};
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::support::nodes::unwrap;

const TYPE_WRAPPERS: [&str; 5] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression", "TSTypeAssertion", "ChainExpression"];
const LIST_METHODS: [&str; 5] = ["filter", "map", "flatMap", "toSorted", "toReversed"];
const ORDERINGS: [&str; 2] = ["sort", "reverse"];
const OBJECT_LISTINGS: [&str; 4] = ["keys", "values", "entries", "fromEntries"];

/// `plainExpression`.
pub fn plain_expression(node: Node) -> Node {
    unwrap(node, &TYPE_WRAPPERS)
}

fn fresh_call(call: Node) -> Option<String> {
    let callee = plain_expression(call.node("callee")?);
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return None;
    }
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    let method = property.name()?;
    let object = callee.node("object");
    if object.is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("Object")) && OBJECT_LISTINGS.contains(&method.as_ref()) {
        let shape = if method == "fromEntries" { "object" } else { "array" };
        return Some(format!("the new {shape} from `Object.{method}(...)`"));
    }
    let reordered_copy = ORDERINGS.contains(&method.as_ref()) && object.is_some_and(|object| plain_expression(object).is("ArrayExpression"));
    (reordered_copy || LIST_METHODS.contains(&method.as_ref())).then(|| format!("the new array from `.{method}(...)`"))
}

/// `freshValue`.
pub fn fresh_value(node: Node) -> Option<String> {
    let plain = plain_expression(node);
    match plain.kind() {
        "ObjectExpression" => Some("a new object".to_string()),
        "ArrayExpression" => Some("a new array".to_string()),
        "CallExpression" => fresh_call(plain),
        _ => None,
    }
}

/// `branchesOf`: the values `??`, `||` and `? :` choose between.
pub fn branches_of(node: Node) -> Vec<Node> {
    let plain = plain_expression(node);
    let sides = match plain.kind() {
        "ConditionalExpression" => ["consequent", "alternate"],
        "LogicalExpression" if plain.text("operator").as_deref() != Some("&&") => ["left", "right"],
        _ => return vec![plain],
    };
    sides.into_iter().filter_map(|side| plain.node(side)).flat_map(branches_of).collect()
}

fn is_function_result(node: Node) -> bool {
    let plain = plain_expression(node);
    if plain.is("LogicalExpression") {
        return plain.node("right").is_some_and(is_function_result);
    }
    let keyed = plain.node("callee").map(plain_expression).is_some_and(|callee| {
        callee.is("MemberExpression") && callee.node("property").is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some("get"))
    });
    plain.is("CallExpression") && !keyed
}

fn selected_branches(node: Node) -> Vec<Node> {
    let plain = plain_expression(node);
    let sides: Vec<Node> = match plain.kind() {
        "LogicalExpression" if plain.text("operator").as_deref() != Some("&&") => {
            let fallback = plain.node("right").filter(|_| !plain.node("left").is_some_and(is_function_result));
            plain.node("left").into_iter().chain(fallback).collect()
        }
        "ConditionalExpression" => ["consequent", "alternate"].into_iter().filter_map(|side| plain.node(side)).collect(),
        _ => return vec![plain],
    };
    sides.into_iter().flat_map(selected_branches).collect()
}

/// `freshBranch`.
pub fn fresh_branch(node: Node) -> Option<String> {
    selected_branches(node).into_iter().find_map(fresh_value)
}

pub fn returned_expressions(function: Node) -> Vec<Node> {
    let Some(body) = function.node("body") else { return Vec::new() };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    own_nodes(body).into_iter().filter(|node| node.is("ReturnStatement")).filter_map(|node| node.node("argument")).collect()
}

/// `freshReturn`: the description of the first returned value the function describes as new.
pub fn fresh_return(function: Node, describe: impl Fn(Node) -> Option<String>) -> Option<String> {
    returned_expressions(function).into_iter().find_map(describe)
}

/// `functionOf`: an inline function, or the one a name of this file is declared as.
pub fn function_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    let plain = plain_expression(node);
    if plain.is("ArrowFunctionExpression") || plain.is("FunctionExpression") {
        return Some(plain);
    }
    if !plain.is("Identifier") {
        return None;
    }
    variable_of(scopes, plain)?;
    let definitions = defs(scopes, plain);
    let [definition] = definitions.as_slice() else { return None };
    const_function_of(definition)
}
