//! `stores/fresh-values.mts`: which expressions are a new value on every evaluation.
use crate::typescript::rules::react::own_nodes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::support::nodes::unwrap;

const TYPE_WRAPPERS: [&str; 5] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression", "TSTypeAssertion", "ChainExpression"];
const LIST_METHODS: [&str; 5] = ["filter", "map", "flatMap", "toSorted", "toReversed"];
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
    LIST_METHODS.contains(&method.as_ref()).then(|| format!("the new array from `.{method}(...)`"))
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

fn returned_expressions(function: Node) -> Vec<Node> {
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
