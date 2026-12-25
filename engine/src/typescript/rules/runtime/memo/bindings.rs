//! `cache-bindings.mts` (first half): the assignments that cache a value and the guards that make them a cache.
use crate::typescript::rules::runtime::globals::{arguments_owner, is_built_in};
use crate::typescript::rules::runtime::lifecycles::scopes::{is_function, source_of};
use crate::typescript::rules::support::nodes::unwrap_expression;
use crate::typescript::rules::support::scope::{DefKind, ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;

const CACHING_OPERATORS: [&str; 3] = ["=", "??=", "||="];

/// `CacheBinding`: the text of the cached target and whether the assignment is a logical one.
pub struct CacheBinding {
    pub text: String,
    pub logical: bool,
}

fn is_this_field(expression: Node) -> bool {
    expression.is("MemberExpression")
        && expression
            .node("object")
            .is_some_and(|object| object.is("ThisExpression"))
        && !expression.flag("computed")
}

fn outlives_call(scopes: &Scopes, identifier: Node, assignment: Node) -> bool {
    let Some(name) = identifier.name() else { return false };
    let function = assignment.ancestors().find(|node| is_function(*node));
    let Some(variable) = scopes.find_by_name(&name, assignment) else {
        return implicit_outlives(identifier, &name, function);
    };
    let declared = scopes
        .defs(variable)
        .iter()
        .all(|definition| definition.kind == DefKind::Variable);
    let Some((kind, block)) = scopes.scope_of(variable) else {
        return false;
    };
    let long = matches!(kind, ScopeKind::Function | ScopeKind::Module | ScopeKind::Global);
    declared && long && Some(block) != function
}

/// A variable no declaration in the file makes, which has no definitions: `arguments` of the nearest function that
/// is not an arrow, or a built-in global of the program.
fn implicit_outlives(identifier: Node, name: &str, function: Option<Node>) -> bool {
    let block = if name == "arguments" {
        arguments_owner(identifier)
    } else {
        is_built_in(name)
            .then(|| identifier.ancestors().find(|ancestor| ancestor.is("Program")))
            .flatten()
    };
    block.is_some() && block != function
}

/// `cacheBinding`.
pub fn cache_binding(scopes: &Scopes, source: &str, assignment: Node) -> Option<CacheBinding> {
    let operator = assignment.text("operator")?;
    if !CACHING_OPERATORS.contains(&operator.as_ref()) {
        return None;
    }
    let target = unwrap_expression(assignment.node("left")?);
    let kept = is_this_field(target) || (target.is("Identifier") && outlives_call(scopes, target, assignment));
    kept.then(|| CacheBinding {
        text: source_of(source, target).to_string(),
        logical: operator != "=",
    })
}

/// `isBinding`: the node, unwrapped, is written as the cached target.
pub fn is_binding(source: &str, node: Node, binding: &CacheBinding) -> bool {
    source_of(source, unwrap_expression(node)) == binding.text
}

fn returned_values<'v>(function: Node<'v>) -> Vec<Node<'v>> {
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    body.descendants()
        .into_iter()
        .filter(|node| node.is("ReturnStatement"))
        .filter_map(|node| node.node("argument"))
        .collect()
}

fn reads_binding(source: &str, value: Node, binding: &CacheBinding) -> bool {
    let awaited = if value.is("AwaitExpression") {
        value.node("argument")
    } else {
        Some(value)
    };
    let Some(inner) = awaited.map(unwrap_expression) else {
        return false;
    };
    let on_left = |node: Node| node.node("left").is_some_and(|left| is_binding(source, left, binding));
    is_binding(source, inner, binding)
        || (inner.is("LogicalExpression") && on_left(inner))
        || (inner.is("AssignmentExpression") && on_left(inner))
}

fn logical_guard(source: &str, assignment: Node, binding: &CacheBinding) -> bool {
    let guarded = assignment.parent().is_some_and(|parent| {
        parent.is("LogicalExpression")
            && parent.node("right") == Some(assignment)
            && parent
                .node("left")
                .is_some_and(|left| is_binding(source, left, binding))
    });
    binding.logical || guarded
}

/// `isGuarded`.
pub fn is_guarded(source: &str, binding: &CacheBinding, function: Node, assignment: Node) -> bool {
    if logical_guard(source, assignment, binding) {
        return true;
    }
    let Some(body) = function.node("body") else {
        return false;
    };
    let tested = body.descendants().into_iter().any(|node| {
        matches!(node.kind(), "IfStatement" | "ConditionalExpression")
            && node.node("test").is_some_and(|test| {
                test.descendants()
                    .into_iter()
                    .any(|part| is_binding(source, part, binding))
            })
    });
    tested
        && returned_values(function)
            .into_iter()
            .any(|value| reads_binding(source, value, binding))
}
