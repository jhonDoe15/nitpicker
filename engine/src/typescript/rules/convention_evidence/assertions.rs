//! The assertion helpers of a test file: `use:<name>` for the root of the call a test ends with when nothing in the
//! test asserts, and `def:<name>` for a function that asserts or throws.
use crate::typescript::rules::support::view::{Node, View};
use std::borrow::Cow;

const TEST_ROOTS: [&str; 2] = ["it", "test"];
const TEST_MODIFIERS: [&str; 10] = [
    "only",
    "skip",
    "concurrent",
    "sequential",
    "each",
    "for",
    "fails",
    "todo",
    "runIf",
    "skipIf",
];
const ASSERTIONS: [&str; 4] = ["expect", "assert", "expectTypeOf", "assertType"];

fn identifier(node: Node) -> Option<String> {
    node.is("Identifier").then(|| node.name().map(Cow::into_owned))?
}

fn root_name(expression: Option<Node>) -> Option<String> {
    let mut node = expression?;
    loop {
        node = match node.kind() {
            "CallExpression" => node.node("callee")?,
            "MemberExpression" => node.node("object")?,
            _ => return identifier(node),
        };
    }
}

fn is_modifier(member: Node) -> bool {
    let name = member.node("property").and_then(|property| property.name());
    !member.flag("computed") && name.is_some_and(|name| TEST_MODIFIERS.contains(&name.as_ref()))
}

fn is_test_head(callee: Option<Node>) -> bool {
    let mut head = callee;
    while let Some(node) = head {
        head = match node.kind() {
            "CallExpression" => node.node("callee"),
            "TaggedTemplateExpression" => node.node("tag"),
            "MemberExpression" if is_modifier(node) => node.node("object"),
            _ => return identifier(node).is_some_and(|name| TEST_ROOTS.contains(&name.as_str())),
        };
    }
    false
}

fn is_function(node: Node) -> bool {
    node.is("ArrowFunctionExpression") || node.is("FunctionExpression")
}

fn within<'v>(root: Node<'v>) -> impl Iterator<Item = Node<'v>> {
    std::iter::once(root).chain(root.subtree())
}

fn asserts(root: Node) -> bool {
    within(root).any(|node| {
        node.is("CallExpression")
            && root_name(node.node("callee")).is_some_and(|name| ASSERTIONS.contains(&name.as_str()))
    })
}

fn last_expression(body: Node<'_>) -> Option<Node<'_>> {
    if !body.is("BlockStatement") {
        return Some(body);
    }
    let last = body.nodes("body").last().copied()?;
    match last.kind() {
        "ExpressionStatement" => last.node("expression"),
        "ReturnStatement" => last.node("argument"),
        _ => None,
    }
}

fn last_call(body: Node<'_>) -> Option<Node<'_>> {
    let mut node = last_expression(body)?;
    loop {
        node = match node.kind() {
            "AwaitExpression" => node.node("argument")?,
            "ChainExpression" | "TSNonNullExpression" => node.node("expression")?,
            "CallExpression" => return Some(node),
            _ => return None,
        };
    }
}

fn used(node: Node) -> Vec<String> {
    if !(node.is("CallExpression") && is_test_head(node.node("callee"))) {
        return Vec::new();
    }
    let callbacks = node
        .nodes("arguments")
        .into_iter()
        .filter(|argument| is_function(*argument));
    callbacks
        .filter_map(|callback| callback.node("body"))
        .filter(|body| !asserts(*body))
        .filter_map(|body| root_name(last_call(body)))
        .collect()
}

fn defined(node: Node) -> Option<String> {
    let (name, body) = match node.kind() {
        "FunctionDeclaration" => (node.node("id"), node.node("body")),
        "VariableDeclarator" => {
            let function = node.node("init").filter(|init| is_function(*init));
            (node.node("id"), function.and_then(|function| function.node("body")))
        }
        _ => return None,
    };
    let (name, body) = (identifier(name?)?, body?);
    let checks = asserts(body) || within(body).any(|inner| inner.is("ThrowStatement"));
    checks.then_some(name)
}

pub fn evidence(view: &View) -> Vec<String> {
    let nodes: Vec<Node> = within(view.program()).collect();
    let uses = nodes
        .iter()
        .flat_map(|node| used(*node))
        .map(|name| format!("use:{name}"));
    let definitions = nodes
        .iter()
        .filter_map(|node| defined(*node))
        .map(|name| format!("def:{name}"));
    let mut found: Vec<String> = Vec::new();
    for each in uses.chain(definitions) {
        if !found.contains(&each) {
            found.push(each);
        }
    }
    found
}
