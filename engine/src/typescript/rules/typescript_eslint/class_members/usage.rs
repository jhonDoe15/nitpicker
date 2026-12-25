//! `countReference`: whether a use of a member only writes it.
use crate::typescript::rules::support::view::Node;

fn is_statement(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("ExpressionStatement"))
}

fn is_only_assigned(node: Node, parent: Node) -> bool {
    let assigns = matches!(
        parent.kind(),
        "AssignmentExpression" | "ForInStatement" | "ForOfStatement" | "AssignmentPattern"
    );
    if !assigns || parent.node("left") != Some(node) {
        return false;
    }
    let combines = parent.is("AssignmentExpression") && parent.text("operator").as_deref() != Some("=");
    !combines || (is_statement(parent.parent()) && !decides_a_call(parent))
}

/// `this.closing ??= close()`: the value the member holds decides whether the call runs.
fn decides_a_call(assignment: Node) -> bool {
    let logical = matches!(assignment.text("operator").as_deref(), Some("??=" | "||=" | "&&="));
    let mut waiting: Vec<Node> = assignment.node("right").filter(|_| logical).into_iter().collect();
    while let Some(node) = waiting.pop() {
        match node.kind() {
            "CallExpression" | "NewExpression" | "ImportExpression" | "TaggedTemplateExpression" => return true,
            "FunctionExpression" | "ArrowFunctionExpression" | "ClassExpression" => {}
            _ => waiting.extend(node.children()),
        }
    }
    false
}

/// `node` is the member expression, or the parent of a private name.
pub fn is_write(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    is_only_assigned(node, parent)
        || match parent.kind() {
            "UpdateExpression" => is_statement(parent.parent()),
            "Property" => {
                parent.node("value") == Some(node) && parent.parent().is_some_and(|holder| holder.is("ObjectPattern"))
            }
            "RestElement" | "ArrayPattern" => true,
            _ => false,
        }
}

const CASTS: [&str; 5] = [
    "TSAsExpression",
    "TSTypeAssertion",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "ChainExpression",
];

/// The expression without the casts around it: `this` of `(this as unknown as Row)`.
pub fn bare(expression: Node) -> Node {
    let inside = |node: &Node<'_>| node.node("expression").is_some() && CASTS.contains(&node.kind());
    std::iter::successors(Some(expression), |node| {
        if inside(node) { node.node("expression") } else { None }
    })
    .last()
    .unwrap_or(expression)
}

const WHOLE_OBJECT_METHODS: [&str; 5] = ["assign", "entries", "getOwnPropertyNames", "keys", "values"];

/// `Object.keys(this)`, `JSON.stringify(this)` and the like, which read every field.
pub fn reads_whole_arguments(call: Node) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    let owner = callee.node("object").and_then(|object| object.name());
    let method = callee.node("property").and_then(|property| property.name());
    match (owner.as_deref(), method.as_deref()) {
        (Some("Object"), Some(method)) => WHOLE_OBJECT_METHODS.contains(&method),
        (Some("JSON"), Some("stringify")) | (Some("Reflect"), Some("ownKeys")) => true,
        _ => callee.name().as_deref() == Some("structuredClone"),
    }
}
