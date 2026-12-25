//! `null-targets.mts`: the names a null test is about and the node walks the rule uses.
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::{ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;

pub fn target_key(node: Node) -> Option<String> {
    if node.is("Identifier") {
        let name = node.name()?;
        return (name != "undefined").then(|| name.into_owned());
    }
    if node.is("MemberExpression")
        && !node.flag("computed")
        && node.node("object").is_some_and(|object| object.is("ThisExpression"))
    {
        let property = node.node("property")?;
        let name = property.name()?;
        return Some(if property.is("Identifier") {
            format!("this.{name}")
        } else {
            format!("this.#{name}")
        });
    }
    None
}

fn is_nullish(node: Node) -> bool {
    (node.is("Literal") && node.text("raw").as_deref() == Some("null"))
        || (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
        || (node.is("UnaryExpression") && node.text("operator").as_deref() == Some("void"))
}

fn compared_key(test: Node) -> Option<String> {
    let operator = test.text("operator")?;
    if operator != "==" && operator != "===" {
        return None;
    }
    let (left, right) = (test.node("left")?, test.node("right")?);
    if is_nullish(right) {
        return target_key(left);
    }
    if is_nullish(left) { target_key(right) } else { None }
}

pub fn null_target(test: Node) -> Option<String> {
    let mut operands = vec![test];
    let mut keys = Vec::new();
    let mut at = 0;
    while at < operands.len() {
        let operand = operands[at];
        at += 1;
        if operand.is("LogicalExpression") && operand.text("operator").as_deref() == Some("||") {
            operands.extend(operand.node("left"));
            operands.extend(operand.node("right"));
        } else {
            keys.push(if operand.is("BinaryExpression") {
                compared_key(operand)
            } else {
                None
            });
        }
    }
    let first = keys.first().cloned().flatten();
    keys.iter().all(|key| *key == first).then_some(first).flatten()
}

fn own_children(node: Node) -> Vec<Node> {
    let skipped = match node.kind() {
        "Property" | "MethodDefinition" | "PropertyDefinition" if !node.flag("computed") => node.node("key"),
        "MemberExpression" if !node.flag("computed") => node.node("property"),
        _ => None,
    };
    let mut children: Vec<Node> = node
        .children()
        .into_iter()
        .filter(|child| Some(*child) != skipped)
        .collect();
    children.sort_by_key(|child| child.start());
    children
}

/// `collectNodes`: breadth first, entering a function only when `enters` says so.
pub fn collect_nodes<'v>(root: Node<'v>, enters: impl Fn(Node<'v>) -> bool) -> Vec<Node<'v>> {
    let mut visited = vec![root];
    let mut at = 0;
    while at < visited.len() {
        let node = visited[at];
        at += 1;
        if !is_function(node) || enters(node) {
            visited.extend(own_children(node));
        }
    }
    visited
}

pub fn nodes_within(root: Node) -> Vec<Node> {
    collect_nodes(root, |node| node == root)
}

pub fn mentions(node: Node, key: &str) -> bool {
    nodes_within(node)
        .into_iter()
        .any(|inner| target_key(inner).as_deref() == Some(key))
}

fn declared_below_root(scopes: &Scopes, node: Node, name: &str) -> bool {
    let below = scopes.variable_by_name(name, node.start()).is_some_and(|symbol| {
        !matches!(
            scopes.scope_of(symbol),
            Some((ScopeKind::Module | ScopeKind::Global, _))
        )
    });
    below
        || node.ancestors().any(|ancestor| match ancestor.kind() {
            "ClassDeclaration" | "ClassExpression" | "FunctionExpression" => {
                ancestor.node("id").is_some_and(|id| id.name().as_deref() == Some(name))
            }
            _ => false,
        })
        || (name == "arguments"
            && node
                .ancestors()
                .any(|ancestor| matches!(ancestor.kind(), "FunctionDeclaration" | "FunctionExpression")))
}

/// `isSharedKey`: a `this` member, or a name declared at module or global level or not at all.
pub fn is_shared_key(key: &str, node: Node, scopes: &Scopes) -> bool {
    key.starts_with("this.") || !declared_below_root(scopes, node, key)
}
