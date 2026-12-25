//! Pooled connections, query runners, sessions and locks released after code that can fail. Ported from
//! `release-facts.mts`.
pub mod outside_finally;

use super::walk::{name_of, walk, without_nested};
use crate::typescript::rules::support::view::Node;

const ACQUIRES: &[&str] = &[
    "createQueryRunner",
    "getConnection",
    "connect",
    "acquire",
    "checkout",
    "lock",
    "getReader",
    "startSession",
    "rollup",
    "rolldown",
];
const RELEASES: &[&str] = &[
    "release",
    "releaseLock",
    "unlock",
    "close",
    "end",
    "destroy",
    "dispose",
    "endSession",
    "disconnect",
];
const ESCAPING_METHODS: &[&str] = &["push", "set", "add", "register", "track", "unshift"];
const SCOPES: &[&str] = &[
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "ClassDeclaration",
    "ClassExpression",
];

/// The node under awaits, `as`, optional chains and non-null assertions, and whether an await was among them.
fn unwrapped(mut node: Node) -> (Node, bool) {
    let mut awaited = false;
    loop {
        let inner = match node.kind() {
            "AwaitExpression" => {
                awaited = true;
                node.node("argument")
            }
            "TSAsExpression" | "ChainExpression" | "TSNonNullExpression" => node.node("expression"),
            _ => None,
        };
        match inner {
            Some(inner) => node = inner,
            None => return (node, awaited),
        }
    }
}

pub fn own_nodes(root: Node) -> Vec<Node> {
    without_nested(root, SCOPES)
}

/// The name a statement declares for a resource it acquires.
pub fn acquired_name(statement: Node) -> Option<String> {
    let kind = statement.text("kind");
    let declarations = statement.list("declarations");
    if !statement.is("VariableDeclaration")
        || matches!(kind.as_deref(), Some("using" | "await using"))
        || declarations.len() != 1
    {
        return None;
    }
    let declarator = declarations[0]?;
    let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
    let (node, awaited) = unwrapped(declarator.node("init")?);
    if !node.is("CallExpression") {
        return None;
    }
    let callee = node.node("callee")?;
    let method = name_of(if callee.is("MemberExpression") {
        callee.node("property")
    } else {
        Some(callee)
    })?;
    let needs_await = matches!(method.as_str(), "connect" | "acquire" | "lock");
    (ACQUIRES.contains(&method.as_str()) && (awaited || !needs_await))
        .then(|| name_of(Some(id)))
        .flatten()
}

/// The call that releases `name` and its method, when `node` is one.
pub fn release_of<'v>(node: Node<'v>, name: &str) -> Option<(Node<'v>, String)> {
    let (call, _) = unwrapped(node);
    let callee = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))?;
    if name_of(callee.node("object")).as_deref() != Some(name) {
        return None;
    }
    let method = name_of(callee.node("property"))?;
    RELEASES.contains(&method.as_str()).then_some((call, method))
}

pub fn releases_in_recovery(nodes: &[Node], name: &str) -> bool {
    nodes.iter().any(|node| {
        node.is("TryStatement")
            && [
                node.node("finalizer"),
                node.node("handler").and_then(|handler| handler.node("body")),
            ]
            .into_iter()
            .flatten()
            .any(|part| {
                own_nodes(part)
                    .into_iter()
                    .any(|inner| release_of(inner, name).is_some())
            })
    })
}

fn used_by(node: Node, name: &str) -> bool {
    node.is("CallExpression")
        && node.node("callee").is_some_and(|callee| {
            callee.is("MemberExpression") && name_of(callee.node("object")).as_deref() == Some(name)
        })
}

fn handles_itself(node: Node) -> bool {
    node.node("handler").is_some_and(|handler| {
        !own_nodes(handler)
            .iter()
            .any(|inner| inner.is("ThrowStatement") || inner.is("ReturnStatement"))
    })
}

fn exits(node: Node, name: &str) -> bool {
    matches!(
        node.kind(),
        "AwaitExpression" | "YieldExpression" | "ReturnStatement" | "ThrowStatement"
    ) || used_by(node, name)
}

fn swallows_failure(node: Node) -> bool {
    if !node.is("AwaitExpression") {
        return false;
    }
    let Some(call) = node.node("argument").filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let handler = call.list("arguments").first().copied().flatten();
    call.node("callee").is_some_and(|callee| {
        callee.is("MemberExpression") && name_of(callee.node("property")).as_deref() == Some("catch")
    }) && handler.is_some_and(|handler| {
        (handler.is("ArrowFunctionExpression") || handler.is("FunctionExpression"))
            && !own_nodes(handler).iter().any(|inner| inner.is("ThrowStatement"))
    })
}

fn opaque(root: Node, node: Node) -> bool {
    (node != root && SCOPES.contains(&node.kind()))
        || (node.is("TryStatement") && handles_itself(node))
        || swallows_failure(node)
}

pub fn can_fail_before(statements: &[Node], name: &str) -> bool {
    statements.iter().any(|statement| {
        walk(*statement, |node| opaque(*statement, node))
            .into_iter()
            .any(|node| !swallows_failure(node) && exits(node, name))
    })
}

fn escapes_via(identifier: Node) -> bool {
    let Some(parent) = identifier.parent() else {
        return false;
    };
    match parent.kind() {
        "ReturnStatement"
        | "YieldExpression"
        | "ArrayExpression"
        | "VariableDeclarator"
        | "Property"
        | "ArrowFunctionExpression" => true,
        "AssignmentExpression" => parent.node("right") == Some(identifier),
        "CallExpression" => {
            parent.node("callee").is_some_and(|callee| {
                callee.is("MemberExpression")
                    && ESCAPING_METHODS.contains(&name_of(callee.node("property")).unwrap_or_default().as_str())
            }) && parent
                .list("arguments")
                .iter()
                .any(|argument| *argument == Some(identifier))
        }
        _ => false,
    }
}

pub fn escapes(nodes: &[Node], name: &str) -> bool {
    nodes
        .iter()
        .any(|node| node.is("Identifier") && node.name().as_deref() == Some(name) && escapes_via(*node))
}
