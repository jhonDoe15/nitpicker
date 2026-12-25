//! `no-unreleased-solver`: a z3 `Solver`, `Optimize` or `Fixedpoint` created per check and not released on every
//! path. Ported from `no-unreleased-solver.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::catch_names::{declared_symbol, variable_references};
use crate::typescript::rules::runtime::child_heaps::repeated_starts::starts_repeatedly;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::Reference;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const RULE: &str = "no-unreleased-solver";
const MESSAGE: &str = "This solver is created for one check in code that runs many times, and release() is not called on every path. Its native (WebAssembly) memory is freed only when the JavaScript object is garbage collected, which a small worker heap rarely does, so repeated checks pile up native memory that never shrinks. Call release() in a finally after the check.";
const HANDLE_CLASSES: [&str; 3] = ["Solver", "Optimize", "Fixedpoint"];
const RELEASERS: [&str; 2] = ["release", "delete"];
const LISTENER_METHODS: [&str; 5] = ["on", "once", "addListener", "prependListener", "addEventListener"];

/// `propertyName`.
fn property_name(member: Node) -> Option<String> {
    if member.flag("computed") {
        return None;
    }
    member.node("property")?.name().map(Cow::into_owned)
}

fn handle_declarator(node: Node) -> Option<Node> {
    let callee = node.node("callee")?;
    let created = callee.is("MemberExpression")
        && property_name(callee).is_some_and(|name| HANDLE_CLASSES.contains(&name.as_str()));
    let parent = node.parent()?;
    (created && parent.is("VariableDeclarator") && parent.node("id").is_some_and(|id| id.is("Identifier")))
        .then_some(parent)
}

fn member_use<'v>(reference: &Reference<'v>) -> Option<Node<'v>> {
    let parent = reference.identifier.parent()?;
    (parent.is("MemberExpression") && parent.node("object") == Some(reference.identifier)).then_some(parent)
}

fn escapes(references: &[Reference], declarator: Node) -> bool {
    references
        .iter()
        .any(|reference| Some(reference.identifier) != declarator.node("id") && member_use(reference).is_none())
}

fn release_calls<'v>(references: &[Reference<'v>]) -> Vec<Node<'v>> {
    references
        .iter()
        .filter_map(|reference| {
            let member = member_use(reference)?;
            let call = member.parent()?;
            (property_name(member).is_some_and(|name| RELEASERS.contains(&name.as_str()))
                && call.is("CallExpression")
                && call.node("callee") == Some(member))
            .then_some(call)
        })
        .collect()
}

fn in_finalizer(call: Node, declarator: Node) -> bool {
    std::iter::once(call).chain(call.ancestors()).any(|node| {
        node.parent().is_some_and(|parent| {
            parent.is("TryStatement") && parent.node("finalizer") == Some(node) && parent.start() > declarator.end()
        })
    })
}

fn statements_of(node: Node) -> Option<Vec<Node>> {
    match node.kind() {
        "BlockStatement" | "Program" => Some(node.nodes("body")),
        "SwitchCase" => Some(node.nodes("consequent")),
        _ => None,
    }
}

fn is_release_statement(statement: Node, calls: &[Node]) -> bool {
    if !statement.is("ExpressionStatement") {
        return false;
    }
    let Some(expression) = statement.node("expression") else {
        return false;
    };
    let target = if expression.is("AwaitExpression") {
        expression.node("argument")
    } else {
        Some(expression)
    };
    target.is_some_and(|target| calls.contains(&target))
}

fn released_before(from: Node, calls: &[Node], declarator: Node) -> bool {
    let mut child = from;
    for ancestor in from.ancestors() {
        if let Some(statements) = statements_of(ancestor) {
            let index = statements.iter().position(|statement| *statement == child).unwrap_or(0);
            if statements[..index]
                .iter()
                .any(|statement| statement.start() > declarator.end() && is_release_statement(*statement, calls))
            {
                return true;
            }
        }
        if is_function(ancestor) {
            return false;
        }
        child = ancestor;
    }
    false
}

fn returns_of(function: Node<'_>) -> Vec<Node<'_>> {
    function
        .descendants()
        .into_iter()
        .filter(|node| {
            node.is("ReturnStatement") && node.ancestors().find(|ancestor| is_function(*ancestor)) == Some(function)
        })
        .collect()
}

fn ends_by_returning(following: &[Node]) -> bool {
    following
        .last()
        .is_some_and(|last| last.is("ReturnStatement") || last.is("ThrowStatement"))
}

fn released_on_every_path(references: &[Reference], declarator: Node, function: Node) -> bool {
    let calls = release_calls(references);
    if calls.is_empty() {
        return false;
    }
    if calls.iter().any(|call| in_finalizer(*call, declarator)) {
        return true;
    }
    let following: Vec<Node> = declarator
        .parent()
        .and_then(|declaration| declaration.parent())
        .and_then(statements_of)
        .unwrap_or_default()
        .into_iter()
        .filter(|statement| statement.start() > declarator.end())
        .collect();
    returns_of(function)
        .into_iter()
        .filter(|ret| ret.start() > declarator.end())
        .all(|ret| calls.iter().any(|call| ret.contains(*call)) || released_before(ret, &calls, declarator))
        && (ends_by_returning(&following)
            || following
                .iter()
                .any(|statement| is_release_statement(*statement, &calls)))
}

fn is_handler_property(name: &str) -> bool {
    name.strip_prefix("on")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_lowercase()))
}

fn is_listener_function(function: Node) -> bool {
    let Some(parent) = function.parent() else { return false };
    if parent.is("CallExpression") {
        let name = parent
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(property_name);
        return parent.list("arguments").contains(&Some(function))
            && name.is_some_and(|name| LISTENER_METHODS.contains(&name.as_str()));
    }
    parent.is("AssignmentExpression")
        && parent.node("right") == Some(function)
        && parent
            .node("left")
            .filter(|left| left.is("MemberExpression"))
            .and_then(property_name)
            .is_some_and(|name| is_handler_property(&name))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("NewExpression")) {
        let Some(declarator) = handle_declarator(node) else {
            continue;
        };
        let Some(function) = node.ancestors().find(|ancestor| is_function(*ancestor)) else {
            continue;
        };
        let references = declarator
            .node("id")
            .and_then(|id| declared_symbol(scopes, id).map(|symbol| variable_references(env, id, symbol)))
            .unwrap_or_default();
        if !escapes(&references, declarator)
            && !released_on_every_path(&references, declarator, function)
            && (is_listener_function(function) || starts_repeatedly(env, node))
        {
            found.push(node);
        }
    }
    for node in found {
        context.report_range(RULE, node.start(), Some(node.end()), MESSAGE.to_string());
    }
}
