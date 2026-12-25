//! `isMemberDefinition`: a top-level statement that only fills in a function, class or object defined in this file
//! with values that run nothing: functions, classes, literals, static templates and plain names or member chains.
use crate::typescript::rules::support::scope::{DefKind, ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;

const DESCRIPTOR_CALLS: [&str; 3] = ["assign", "defineProperty", "defineProperties"];
const ARITHMETIC: [&str; 12] = ["+", "-", "*", "/", "%", "**", "<<", ">>", ">>>", "|", "&", "^"];
const SIGNS: [&str; 2] = ["+", "-"];
const VALUE_WRAPPERS: [&str; 4] = [
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
];

fn last_of<'v>(start: Node<'v>, next: impl Fn(Node<'v>) -> Option<Node<'v>>) -> Node<'v> {
    let mut current = start;
    while let Some(following) = next(current) {
        current = following;
    }
    current
}

fn is_static_chain(node: Node) -> bool {
    last_of(node, |current| {
        if current.is("MemberExpression") && !current.flag("computed") {
            current.node("object")
        } else {
            None
        }
    })
    .is("Identifier")
}

fn is_plain_key(property: Node) -> bool {
    let key = if property.is("Property") {
        property.node("key")
    } else {
        property.node("property")
    };
    !property.flag("computed")
        || key.is_some_and(|key| key.is("Literal") || key.is("Identifier") || is_static_chain(key))
}

fn member_root(node: Node) -> Option<Node> {
    let end = last_of(node, |current| {
        if current.is("MemberExpression") && is_plain_key(current) {
            current.node("object")
        } else {
            None
        }
    });
    end.is("Identifier").then_some(end)
}

fn assignment_chain(node: Node) -> Vec<Node> {
    let mut chain = vec![node];
    while let Some(last) = chain
        .last()
        .copied()
        .filter(|last| last.is("AssignmentExpression"))
        .and_then(|last| last.node("right"))
    {
        chain.push(last);
    }
    chain
}

fn is_fresh_object(init: Node) -> bool {
    let value = *assignment_chain(init).last().unwrap_or(&init);
    if !value.is("CallExpression") {
        return matches!(
            value.kind(),
            "ObjectExpression" | "FunctionExpression" | "ArrowFunctionExpression" | "ClassExpression"
        );
    }
    let Some(callee) = value.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    member_root(callee).and_then(|root| root.name()).as_deref() == Some("Object")
        && callee
            .node("property")
            .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some("create"))
}

fn is_local_definition(scopes: &Scopes, identifier: Node) -> bool {
    let Some(symbol) = scopes.variable_named(identifier) else {
        return false;
    };
    let top_level = scopes
        .scope_of(symbol)
        .is_some_and(|(kind, block)| block.is("Program") && matches!(kind, ScopeKind::Module | ScopeKind::Global));
    let defs = scopes.defs(symbol);
    let Some(definition) = defs.first() else { return false };
    if !top_level {
        return false;
    }
    match definition.kind {
        DefKind::FunctionName | DefKind::ClassName => true,
        DefKind::Variable => definition.node.node("init").is_some_and(is_fresh_object),
        _ => false,
    }
}

fn is_local_member(scopes: &Scopes, node: Node) -> bool {
    member_root(node).is_some_and(|root| is_local_definition(scopes, root))
}

fn has_operator(node: Node, kind: &str, operators: &[&str]) -> bool {
    node.is(kind)
        && node
            .text("operator")
            .is_some_and(|operator| operators.contains(&operator.as_ref()))
}

fn is_arithmetic(node: Node) -> bool {
    has_operator(node, "BinaryExpression", &ARITHMETIC)
}

fn is_signed(node: Node) -> bool {
    has_operator(node, "UnaryExpression", &SIGNS)
}

fn nested_values(node: Node) -> Vec<Node> {
    if node.is("ObjectExpression") {
        return node
            .nodes("properties")
            .into_iter()
            .filter_map(|property| {
                if property.is("Property") {
                    property.node("value")
                } else {
                    Some(property)
                }
            })
            .collect();
    }
    if node.is("ArrayExpression") {
        return node.list("elements").into_iter().flatten().collect();
    }
    if is_arithmetic(node) {
        return node.node("left").into_iter().chain(node.node("right")).collect();
    }
    if is_signed(node) {
        node.node("argument").into_iter().collect()
    } else {
        Vec::new()
    }
}

fn is_definition_leaf(value: Node) -> bool {
    let inner = last_of(value, |current| {
        if VALUE_WRAPPERS.contains(&current.kind()) {
            current.node("expression")
        } else {
            None
        }
    });
    if inner.is("Identifier") || inner.is("MemberExpression") {
        return is_static_chain(inner);
    }
    let static_template = inner.is("TemplateLiteral") && inner.nodes("expressions").is_empty();
    static_template
        || matches!(
            inner.kind(),
            "FunctionExpression" | "ArrowFunctionExpression" | "ClassExpression" | "Literal"
        )
}

fn is_definition_part(node: Node) -> bool {
    if node.is("ObjectExpression") {
        return node
            .nodes("properties")
            .into_iter()
            .all(|property| property.is("Property") && is_plain_key(property));
    }
    node.is("ArrayExpression") || is_arithmetic(node) || is_signed(node) || is_definition_leaf(node)
}

fn all_parts(value: Node, is_part: impl Fn(Node) -> bool) -> bool {
    let mut pending = vec![value];
    while let Some(node) = pending.pop() {
        if !is_part(node) {
            return false;
        }
        pending.extend(nested_values(node));
    }
    true
}

fn is_definition_value(value: Node) -> bool {
    all_parts(value, is_definition_part)
}

fn is_exported_value(value: Node) -> bool {
    all_parts(value, |node| is_definition_part(node) && !node.is("ClassExpression"))
}

fn is_global_name(scopes: &Scopes, node: Node, name: &str) -> bool {
    scopes
        .variable_by_name(name, node.start())
        .is_none_or(|symbol| scopes.defs(symbol).is_empty())
}

fn is_global_object(scopes: &Scopes, node: Node) -> bool {
    node.is("Identifier") && node.name().as_deref() == Some("Object") && is_global_name(scopes, node, "Object")
}

fn is_descriptor_call(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let arguments = call.nodes("arguments");
    let Some((target, rest)) = arguments.split_first() else {
        return false;
    };
    callee
        .node("object")
        .is_some_and(|object| is_global_object(scopes, object))
        && callee.node("property").is_some_and(|property| {
            property.is("Identifier")
                && property
                    .name()
                    .is_some_and(|name| DESCRIPTOR_CALLS.contains(&name.as_ref()))
        })
        && is_local_member(scopes, *target)
        && rest.iter().all(|argument| is_definition_value(*argument))
}

fn is_member_assignment_link(scopes: &Scopes, node: Node) -> bool {
    node.is("AssignmentExpression")
        && node.text("operator").as_deref() == Some("=")
        && node
            .node("left")
            .is_some_and(|left| left.is("MemberExpression") && is_local_member(scopes, left))
}

fn is_export_target(scopes: &Scopes, node: Node) -> bool {
    let Some(root) = member_root(node) else { return false };
    let Some(name) = root.name().filter(|name| is_global_name(scopes, root, name)) else {
        return false;
    };
    if name == "exports" {
        return true;
    }
    let mut member = node;
    while let Some(object) = member
        .node("object")
        .filter(|object| member.is("MemberExpression") && object.is("MemberExpression"))
    {
        member = object;
    }
    let exports = member.node("property").and_then(|property| property.name()).as_deref() == Some("exports");
    name == "module" && member.is("MemberExpression") && !member.flag("computed") && exports
}

fn is_export_link(scopes: &Scopes, node: Node) -> bool {
    has_operator(node, "AssignmentExpression", &["="])
        && node.node("left").is_some_and(|left| is_export_target(scopes, left))
}

fn writes_member(node: Node) -> bool {
    node.node("left").is_some_and(|left| left.is("MemberExpression"))
}

pub fn is_constant_export(scopes: &Scopes, expression: Node) -> bool {
    let chain = assignment_chain(expression);
    let Some((value, links)) = chain.split_last() else {
        return false;
    };
    links.iter().all(|link| is_export_link(scopes, *link))
        && links.iter().any(|link| writes_member(*link))
        && is_exported_value(*value)
}

pub fn is_member_definition(scopes: &Scopes, expression: Node) -> bool {
    if expression.is("CallExpression") {
        return is_descriptor_call(scopes, expression);
    }
    let chain = assignment_chain(expression);
    let Some((value, links)) = chain.split_last() else {
        return false;
    };
    !links.is_empty()
        && links.iter().all(|link| is_member_assignment_link(scopes, *link))
        && is_definition_value(*value)
}
