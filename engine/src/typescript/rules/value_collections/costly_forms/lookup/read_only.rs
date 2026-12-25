//! `read-only-uses.mts`: whether a use of a receiver only reads it.
use super::super::runs::method_call_on;
use crate::typescript::rules::repeated_runs::{member_name, outer_of, unwrapped};
use crate::typescript::rules::support::view::Node;

const READ_METHODS: &[&str] = &[
    "at",
    "concat",
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "reduce",
    "reduceRight",
    "slice",
    "some",
    "values",
];

fn is_pattern_target(parent: Option<Node>, outer: Node) -> bool {
    let Some(parent) = parent else { return false };
    match parent.kind() {
        "ArrayPattern" | "RestElement" => true,
        "AssignmentPattern" | "ForOfStatement" | "ForInStatement" => parent.node("left") == Some(outer),
        "Property" => {
            parent.node("value") == Some(outer) && parent.parent().is_some_and(|object| object.is("ObjectPattern"))
        }
        _ => false,
    }
}

/// `isAssignmentTarget`.
pub fn is_assignment_target(node: Node) -> bool {
    let outer = outer_of(node);
    let parent = outer.parent();
    parent.is_some_and(|parent| {
        (parent.is("AssignmentExpression") && parent.node("left") == Some(outer))
            || (parent.is("UpdateExpression") && parent.node("argument") == Some(outer))
            || (parent.is("UnaryExpression")
                && parent.text("operator").as_deref() == Some("delete")
                && parent.node("argument") == Some(outer))
    }) || is_pattern_target(parent, outer)
}

fn is_copying_use(parent: Node, outer: Node) -> bool {
    match parent.kind() {
        "ForOfStatement" => parent.node("right") == Some(outer),
        "SpreadElement" => parent.parent().is_some_and(|array| array.is("ArrayExpression")),
        "VariableDeclarator" => {
            parent.node("init") == Some(outer) && parent.node("id").is_some_and(|id| id.is("ArrayPattern"))
        }
        _ => false,
    }
}

/// `isHookDependency`: a place in the dependency array of a hook.
pub fn is_hook_dependency(array: Node) -> bool {
    let Some(call) = array.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let hook = call
        .node("callee")
        .filter(|callee| callee.is("Identifier"))
        .and_then(|callee| callee.name());
    array.is("ArrayExpression")
        && call.list("arguments").get(1).copied().flatten() == Some(array)
        && hook.is_some_and(|name| {
            name.strip_prefix("use")
                .is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase()))
        })
}

/// `isReadOnlyUse`.
pub fn is_read_only_use(node: Node) -> bool {
    let outer = outer_of(node);
    let Some(parent) = outer.parent() else { return false };
    if is_copying_use(parent, outer) || is_hook_dependency(parent) {
        return true;
    }
    let Some(method) = method_call_on(node) else {
        return false;
    };
    if method.call.is_some() {
        return method.name.as_deref().is_some_and(|name| READ_METHODS.contains(&name));
    }
    let Some(member) = method.member else { return false };
    (method.name.as_deref() == Some("length") || method.name.is_none()) && !is_assignment_target(member)
}

/// `isPrivateField`.
pub fn is_private_field(class_body: Node, field: &str) -> bool {
    class_body.nodes("body").into_iter().any(|element| {
        if element.is("PropertyDefinition") {
            let Some(key) = element.node("key") else { return false };
            let name = key.name().unwrap_or_default();
            return !element.flag("computed")
                && ((key.is("PrivateIdentifier") && format!("#{name}") == field)
                    || (key.is("Identifier")
                        && name == field
                        && element.text("accessibility").as_deref() == Some("private")));
        }
        if !element.is("MethodDefinition") || element.text("kind").as_deref() != Some("constructor") {
            return false;
        }
        let params = element
            .node("value")
            .map(|value| value.nodes("params"))
            .unwrap_or_default();
        params.into_iter().any(|parameter| {
            parameter.is("TSParameterProperty")
                && parameter.text("accessibility").as_deref() == Some("private")
                && parameter
                    .node("parameter")
                    .is_some_and(|inner| inner.is("Identifier") && inner.name().as_deref() == Some(field))
        })
    })
}

/// `isDedupeComparison`: the call compared with the index of the callback.
pub fn is_dedupe_comparison(call: Node, is_index_parameter: &mut dyn FnMut(Node) -> bool) -> bool {
    let outer = outer_of(call);
    let Some(comparison) = outer.parent().filter(|comparison| comparison.is("BinaryExpression")) else {
        return false;
    };
    if !matches!(
        comparison.text("operator").as_deref(),
        Some("===" | "!==" | "==" | "!=")
    ) {
        return false;
    }
    let other = if comparison.node("left") == Some(outer) {
        comparison.node("right")
    } else {
        comparison.node("left")
    };
    other
        .map(unwrapped)
        .is_some_and(|other| other.is("Identifier") && is_index_parameter(other))
}

/// `fieldNameOf`.
pub fn field_name_of(member: Node) -> Option<String> {
    let property = member.node("property")?;
    if property.is("PrivateIdentifier") {
        return Some(format!("#{}", property.name()?));
    }
    member_name(member)
}
