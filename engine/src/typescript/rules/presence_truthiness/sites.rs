//! Where a truthiness test sits and what its branch does with the value, read from the syntax alone.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};

const REFERENCES: [&str; 3] = ["Identifier", "MemberExpression", "ChainExpression"];
const EXITS: [&str; 4] = [
    "ReturnStatement",
    "ThrowStatement",
    "ContinueStatement",
    "BreakStatement",
];
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

pub fn is_reference(node: Node) -> bool {
    REFERENCES.contains(&node.kind())
}

pub fn source<'t>(text: &'t str, node: Node) -> &'t str {
    &text[node.start() as usize..node.end() as usize]
}

/// `plainText`: the source without optional chaining and non-null marks.
fn plain_text(text: &str, node: Node) -> String {
    source(text, node).replace("?.", ".").replace('!', "")
}

/// `usesValue`: whether the branch reads the tested value again.
pub fn uses_value(text: &str, branch: Node, test: Node) -> bool {
    let wanted = plain_text(text, test);
    branch
        .descendants()
        .into_iter()
        .any(|node| is_reference(node) && plain_text(text, node) == wanted)
}

pub fn exits_at_end(branch: Node) -> bool {
    let last = if branch.is("BlockStatement") {
        branch.nodes("body").last().copied()
    } else {
        Some(branch)
    };
    last.is_some_and(|last| EXITS.contains(&last.kind()))
}

fn is_negation(node: Node) -> bool {
    node.is("UnaryExpression") && node.text("operator").as_deref() == Some("!")
}

pub fn negated_operand(test: Node) -> Option<Node> {
    test.node("argument").filter(|_| is_negation(test))
}

/// `followingStatements`: the statements after this one in the list that holds it.
pub fn following_statements(node: Node) -> Vec<Node> {
    let siblings = node.parent().map(|parent| parent.nodes("body")).unwrap_or_default();
    let at = siblings.iter().position(|sibling| *sibling == node);
    at.map(|at| siblings[at + 1..].to_vec()).unwrap_or_default()
}

/// `isInCondition`: whether the node, through `&&`, `||`, `??` and `!`, is the test of what holds it.
pub fn is_in_condition(node: Node) -> bool {
    let mut child = node;
    for parent in node.ancestors() {
        if !(parent.is("LogicalExpression") || is_negation(parent)) {
            return parent.node("test") == Some(child);
        }
        child = parent;
    }
    false
}

pub fn is_empty_default(node: Node) -> bool {
    node.is("Literal") && (node.text("value").as_deref() == Some("") || node.get("value") == Value::Bool(false))
}

/// `patternNames`: the identifiers of a parameter, functions nested in it not entered.
fn pattern_names(pattern: Node) -> Vec<String> {
    let mut names = Vec::new();
    let mut pending = vec![pattern];
    while let Some(node) = pending.pop() {
        if node.is("Identifier") {
            names.extend(node.name().map(|name| name.into_owned()));
        }
        if node == pattern || !FUNCTIONS.contains(&node.kind()) {
            pending.extend(node.children());
        }
    }
    names
}

/// `returnedExpression`: the body of an arrow function, or what the only statement of a callback returns.
fn returned_expression(function: Node) -> Option<Node> {
    let body = function
        .node("body")
        .filter(|_| function.is("ArrowFunctionExpression") || function.is("FunctionExpression"))?;
    if !body.is("BlockStatement") {
        return Some(body);
    }
    match body.nodes("body")[..] {
        [only] if only.is("ReturnStatement") => only.node("argument"),
        _ => None,
    }
}

fn returned_identifier(body: Node) -> Option<Node> {
    let doubled = negated_operand(body)
        .filter(|inner| inner.is("UnaryExpression"))
        .and_then(|inner| inner.node("argument"));
    Some(doubled.unwrap_or(body)).filter(|value| value.is("Identifier"))
}

/// `predicateSubject`: the parameter a one-parameter callback returns as it is, or as `!!value`.
pub fn predicate_subject(node: Node) -> Option<Node> {
    let [parameter] = node.nodes("params")[..] else {
        return None;
    };
    let returned = returned_identifier(returned_expression(node)?)?;
    let name = returned.name()?;
    pattern_names(parameter)
        .iter()
        .any(|known| *known == *name)
        .then_some(returned)
}

pub fn is_parameter(scopes: &Scopes, node: Node) -> bool {
    if !node.is("Identifier") {
        return false;
    }
    scopes.variable_named(node).is_some_and(|variable| {
        scopes
            .defs(variable)
            .iter()
            .any(|definition| definition.kind == DefKind::Parameter)
    })
}

/// `isFilterCall`: `.filter(predicate)` with one argument; the array and the predicate.
pub fn filter_call(node: Node) -> Option<(Node, Node)> {
    let callee = node
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let named = callee.node("property").and_then(|property| property.name()).as_deref() == Some("filter");
    let [predicate] = node.list("arguments")[..] else {
        return None;
    };
    Some((callee.node("object")?, predicate?)).filter(|_| named)
}
