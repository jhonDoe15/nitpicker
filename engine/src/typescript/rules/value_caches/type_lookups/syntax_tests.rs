//! What counts as a syntax-only test: a few levels of names, literals, members and cheap method calls.
//! Ported from `type-lookups/syntax-tests.mts`.
use super::walks::Walk;
use crate::typescript::rules::runtime::globals::{arguments_owner, is_built_in};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

pub struct TestScope<'c, 'a, 'v> {
    pub scopes: &'c Scopes<'a, 'v>,
    pub walk: &'c Walk<'v>,
    pub lookup_name: Option<String>,
}

const CHEAP_METHODS: [&str; 6] = ["has", "includes", "startsWith", "endsWith", "test", "getText"];
const KIND_PROPERTIES: [&str; 2] = ["kind", "type"];
const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];
const MAX_DEPTH: usize = 3;

fn is_kind_name(name: &str) -> bool {
    name.strip_prefix("is")
        .and_then(|rest| rest.chars().next())
        .is_some_and(|first| first.is_ascii_uppercase())
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn is_typescript_import(scope: &TestScope, identifier: Node) -> bool {
    let Some(symbol) = scope.scopes.declared_named(identifier) else {
        return false;
    };
    let defs = scope.scopes.defs(symbol);
    let Some(definition) = defs.first() else { return false };
    definition.kind == DefKind::ImportBinding
        && definition.node.parent().is_some_and(|parent| {
            parent.is("ImportDeclaration")
                && parent.node("source").and_then(|source| source.text("value")).as_deref() == Some("typescript")
        })
}

pub fn is_typescript_kind_call(scope: &TestScope, callee: Node) -> bool {
    if callee.is("Identifier") {
        return callee.name().is_some_and(|name| is_kind_name(&name)) && is_typescript_import(scope, callee);
    }
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return false;
    }
    let (Some(object), Some(property)) = (callee.node("object"), callee.node("property")) else {
        return false;
    };
    object.is("Identifier")
        && property.is("Identifier")
        && property.name().is_some_and(|name| is_kind_name(&name))
        && is_typescript_import(scope, object)
}

type Expansion<'v> = Option<Vec<(Node<'v>, usize)>>;

fn at<'v>(depth: usize, nodes: impl IntoIterator<Item = Node<'v>>) -> Expansion<'v> {
    Some(nodes.into_iter().map(|node| (node, depth)).collect())
}

/// A name ESLint declares without definitions: a built-in global, or `arguments` inside a non-arrow function.
fn implicit_global(identifier: Node) -> bool {
    identifier.name().is_some_and(|name| {
        if name == "arguments" {
            arguments_owner(identifier).is_some()
        } else {
            is_built_in(&name)
        }
    })
}

fn cheap_local<'v>(scope: &TestScope<'_, '_, 'v>, identifier: Node<'v>, depth: usize) -> Expansion<'v> {
    let Some(symbol) = scope.scopes.declared_named(identifier) else {
        return if implicit_global(identifier) {
            None
        } else {
            Some(Vec::new())
        };
    };
    let defs = scope.scopes.defs(symbol);
    let definition = defs.first()?;
    if !scope.walk.body.contains(definition.name) {
        return Some(Vec::new());
    }
    let constant = defs.len() == 1
        && definition.kind == DefKind::Variable
        && definition
            .node
            .parent()
            .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    let init = if constant { definition.node.node("init") } else { None }?;
    at(depth + 1, [init])
}

fn identifier_children<'v>(scope: &TestScope<'_, '_, 'v>, node: Node<'v>, depth: usize) -> Expansion<'v> {
    let name = node.name()?;
    if scope.lookup_name.as_deref() == Some(name.as_ref()) {
        return None;
    }
    if name == scope.walk.node_name || name == "undefined" {
        Some(Vec::new())
    } else {
        cheap_local(scope, node, depth)
    }
}

fn call_children<'v>(scope: &TestScope<'_, '_, 'v>, node: Node<'v>, depth: usize) -> Expansion<'v> {
    let arguments = node.nodes("arguments");
    if arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return None;
    }
    let callee = node.node("callee")?;
    if is_typescript_kind_call(scope, callee) {
        return at(depth, arguments);
    }
    let cheap = callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee.node("property").is_some_and(|property| {
            property.is("Identifier")
                && property
                    .name()
                    .is_some_and(|name| CHEAP_METHODS.contains(&name.as_ref()))
        });
    if !cheap {
        return None;
    }
    at(depth, arguments.into_iter().chain(callee.node("object")))
}

fn expand<'v>(scope: &TestScope<'_, '_, 'v>, node: Node<'v>, depth: usize) -> Expansion<'v> {
    match node.kind() {
        "Identifier" => identifier_children(scope, node, depth),
        "CallExpression" => call_children(scope, node, depth),
        "UnaryExpression" => {
            if node.text("operator").as_deref() == Some("delete") {
                None
            } else {
                at(depth, node.node("argument"))
            }
        }
        "BinaryExpression" | "LogicalExpression" => at(depth, node.node("left").into_iter().chain(node.node("right"))),
        "Literal" => Some(Vec::new()),
        "TemplateLiteral" => at(depth, node.nodes("expressions")),
        "MemberExpression" => {
            let object = node.node("object").into_iter();
            if node.flag("computed") {
                at(depth, object.chain(node.node("property")))
            } else {
                at(depth, object)
            }
        }
        "ChainExpression" | "TSNonNullExpression" | "TSAsExpression" => at(depth, node.node("expression")),
        _ => None,
    }
}

pub fn is_syntax_only(scope: &TestScope, node: Node) -> bool {
    let mut pending = vec![(node, 0usize)];
    let mut index = 0;
    while index < pending.len() {
        let (item, depth) = pending[index];
        index += 1;
        if depth > MAX_DEPTH {
            return false;
        }
        match expand(scope, item, depth) {
            Some(children) => pending.extend(children),
            None => return false,
        }
    }
    true
}

fn is_kind_operand(scope: &TestScope, node: Node) -> bool {
    node.is("MemberExpression")
        && !node.flag("computed")
        && node.node("property").is_some_and(|property| {
            property.is("Identifier")
                && property
                    .name()
                    .is_some_and(|name| KIND_PROPERTIES.contains(&name.as_ref()))
        })
        && node.node("object").is_some_and(|object| is_syntax_only(scope, object))
}

fn is_kind_value(node: Node) -> bool {
    (node.is("Literal") && node.text("value").is_some()) || (node.is("MemberExpression") && !node.flag("computed"))
}

fn is_kind_leaf(scope: &TestScope, node: Node) -> bool {
    if node.is("CallExpression") {
        let arguments = node.nodes("arguments");
        return node
            .node("callee")
            .is_some_and(|callee| is_typescript_kind_call(scope, callee))
            && arguments.len() == 1
            && is_syntax_only(scope, arguments[0]);
    }
    if !node.is("BinaryExpression")
        || !node
            .text("operator")
            .is_some_and(|operator| EQUALITY.contains(&operator.as_ref()))
    {
        return false;
    }
    let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
        return false;
    };
    (is_kind_operand(scope, left) && is_kind_value(right)) || (is_kind_operand(scope, right) && is_kind_value(left))
}

fn kind_parts(node: Node) -> Vec<Node> {
    if node.is("LogicalExpression") {
        return node.node("left").into_iter().chain(node.node("right")).collect();
    }
    if node.is("UnaryExpression") && node.text("operator").as_deref() == Some("!") {
        node.node("argument").into_iter().collect()
    } else {
        Vec::new()
    }
}

pub fn is_kind_test(scope: &TestScope, node: Node) -> bool {
    let mut pending = vec![node];
    let mut index = 0;
    while index < pending.len() {
        let item = pending[index];
        index += 1;
        let parts = kind_parts(item);
        if parts.is_empty() && !is_kind_leaf(scope, item) {
            return false;
        }
        pending.extend(parts);
    }
    true
}
