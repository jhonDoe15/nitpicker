//! The tree walks a lookup can sit in: lint listeners on broad selectors, visitor callbacks and `for...of` loops.
//! Ported from `type-lookups/walk-contexts.mts`.
use crate::typescript::rules::support::nodes::{function_binding, is_function};
use crate::typescript::rules::support::view::Node;

pub struct Walk<'v> {
    pub word: &'static str,
    pub body: Node<'v>,
    pub node_name: String,
    pub selector: Option<String>,
}

const BROAD_SELECTORS: [&str; 12] = [
    "*",
    "Identifier",
    "MemberExpression",
    "CallExpression",
    "NewExpression",
    "Property",
    "Literal",
    "BinaryExpression",
    "AssignmentExpression",
    "VariableDeclarator",
    "ImportSpecifier",
    "ExportSpecifier",
];
const CHILD_WALKERS: [&str; 2] = ["forEachChild", "visitEachChild"];

fn key_name(property: Node) -> Option<String> {
    let key = property.node("key")?;
    if key.is("Identifier") && !property.flag("computed") {
        return key.name().map(|name| name.into_owned());
    }
    if key.is("Literal") {
        key.text("value").map(|text| text.into_owned())
    } else {
        None
    }
}

fn returned_object_owner<'v>(object: Node<'v>) -> Option<Node<'v>> {
    let parent = object.parent()?;
    if parent.is("ReturnStatement") {
        return parent.ancestors().find(|ancestor| is_function(*ancestor));
    }
    (is_function(parent) && parent.node("body") == Some(object)).then_some(parent)
}

fn is_create_function(node: Option<Node>) -> bool {
    node.and_then(|node| node.parent()).is_some_and(|owner| {
        matches!(owner.kind(), "Property" | "MethodDefinition") && key_name(owner).as_deref() == Some("create")
    })
}

fn listener_selector(function: Node) -> Option<String> {
    let property = function
        .parent()
        .filter(|property| property.is("Property") && property.node("value") == Some(function))?;
    let object = property.parent().filter(|object| object.is("ObjectExpression"))?;
    let selector = key_name(property)?;
    (BROAD_SELECTORS.contains(&selector.as_str()) && is_create_function(returned_object_owner(object)))
        .then_some(selector)
}

fn callee_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    if callee.is("MemberExpression") && !callee.flag("computed") {
        return callee
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name())
            .map(|name| name.into_owned());
    }
    None
}

fn is_child_walk(call: Node) -> bool {
    call.is("CallExpression") && callee_name(call).is_some_and(|name| CHILD_WALKERS.contains(&name.as_str()))
}

fn walks_itself(function: Node, name: &str) -> bool {
    let Some(body) = function.node("body") else {
        return false;
    };
    std::iter::once(body).chain(body.subtree()).any(|node| {
        is_child_walk(node)
            && node
                .nodes("arguments")
                .into_iter()
                .any(|argument| argument.is("Identifier") && argument.name().as_deref() == Some(name))
    })
}

fn is_visitor(function: Node) -> bool {
    if let Some(parent) = function.parent()
        && is_child_walk(parent)
        && parent.nodes("arguments").contains(&function)
    {
        return true;
    }
    function_binding(function)
        .and_then(|id| id.name())
        .is_some_and(|name| walks_itself(function, &name))
}

fn function_walk<'v>(function: Node<'v>) -> Option<Walk<'v>> {
    let first = function
        .list("params")
        .into_iter()
        .next()
        .flatten()
        .filter(|first| first.is("Identifier"))?;
    let node_name = first.name()?.into_owned();
    let body = function.node("body")?;
    if let Some(selector) = listener_selector(function) {
        return Some(Walk {
            word: "lint listener",
            body,
            node_name,
            selector: Some(selector),
        });
    }
    is_visitor(function).then_some(Walk {
        word: "tree visitor",
        body,
        node_name,
        selector: None,
    })
}

fn loop_walk<'v>(statement: Node<'v>) -> Option<Walk<'v>> {
    let left = statement.node("left").filter(|left| left.is("VariableDeclaration"))?;
    let id = left
        .nodes("declarations")
        .into_iter()
        .next()?
        .node("id")
        .filter(|id| id.is("Identifier"))?;
    Some(Walk {
        word: "loop",
        body: statement.node("body")?,
        node_name: id.name()?.into_owned(),
        selector: None,
    })
}

pub fn enclosing_walk<'v>(node: Node<'v>) -> Option<Walk<'v>> {
    let owner = node.ancestors().find(|ancestor| {
        (ancestor.is("ForOfStatement") && ancestor.node("body").is_some_and(|body| body.contains(node)))
            || is_function(*ancestor)
    })?;
    if owner.is("ForOfStatement") {
        loop_walk(owner)
    } else {
        function_walk(owner)
    }
}
