//! The hooks the preset exempts from `rules-of-hooks` (`hook-exemptions.mts`): Storybook `render` and `decorators`
//! functions, Playwright fixture `use` callbacks, static hook methods of a class, and hooks behind a
//! `process.env.NODE_ENV` build-time guard. The rule still reports them as the plugin does; the report carries the
//! exemption as a condition, which the preset does not hold.
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

pub const CONDITION: &str = "preset-exempt-hook";

const OUTSIDE_COMPONENT: &str = "that is neither a React function component nor a custom React Hook function.";
const IN_CLASS: &str = "cannot be called in a class component.";
const CONDITIONAL: &str = "is called conditionally.";
const EARLY_RETURN: &str = "early return?";
const STORY_KEYS: [&str; 2] = ["render", "decorators"];
const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];
const BRANCHING: [&str; 10] = [
    "SwitchCase",
    "ChainExpression",
    "TryStatement",
    "CatchClause",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "AssignmentPattern",
];

enum Guard<'v> {
    Test(Node<'v>),
    Untested,
}

fn key_name(node: Option<Node>) -> Option<String> {
    let node = node.filter(|node| node.is("Property") || node.is("MethodDefinition"))?;
    let key = node
        .node("key")
        .filter(|key| !node.flag("computed") && key.is("Identifier"))?;
    key.name().map(Cow::into_owned)
}

fn is_hook_name(name: &str) -> bool {
    name.strip_prefix("use").is_some_and(|rest| {
        rest.chars()
            .next()
            .is_none_or(|first| first.is_ascii_uppercase() || first.is_ascii_digit())
    })
}

fn is_story_file(file: &str) -> bool {
    let Some((_, extension)) = file.rsplit_once(".stories.") else {
        return false;
    };
    let extension = extension.strip_prefix(['c', 'm']).unwrap_or(extension);
    ["js", "jsx", "ts", "tsx"].contains(&extension)
}

fn branch_test<'v>(child: Node<'v>, parent: Node<'v>) -> Option<Guard<'v>> {
    if parent.is("IfStatement") || parent.is("ConditionalExpression") {
        return parent.node("test").filter(|test| *test != child).map(Guard::Test);
    }
    if parent.is("LogicalExpression") {
        let right = parent.node("right") == Some(child) && parent.text("operator").as_deref() != Some("??");
        return right.then(|| parent.node("left")).flatten().map(Guard::Test);
    }
    BRANCHING.contains(&parent.kind()).then_some(Guard::Untested)
}

fn guards_up_to<'v>(hook: Node<'v>, function: Node<'v>) -> Vec<Guard<'v>> {
    let mut tests = Vec::new();
    let mut child = hook;
    for parent in hook.ancestors() {
        if parent == function {
            break;
        }
        tests.extend(branch_test(child, parent));
        child = parent;
    }
    tests
}

fn outside_nested_functions(root: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        found.push(node);
        pending.extend(node.children().into_iter().filter(|child| !is_function(*child)));
    }
    found
}

fn exits_before(hook: Node, function: Node) -> bool {
    let Some(body) = function.node("body") else {
        return false;
    };
    outside_nested_functions(body)
        .into_iter()
        .any(|node| (node.is("ReturnStatement") || node.is("ThrowStatement")) && node.end() <= hook.start())
}

fn is_member_named<'v>(node: Node<'v>, property: &str) -> Option<Node<'v>> {
    let named = node.is("MemberExpression")
        && !node.flag("computed")
        && node
            .node("property")
            .is_some_and(|key| key.is("Identifier") && key.name().as_deref() == Some(property));
    named.then(|| node.node("object")).flatten()
}

fn is_node_env(node: Node) -> bool {
    is_member_named(node, "NODE_ENV")
        .and_then(|env| is_member_named(env, "env"))
        .is_some_and(|process| process.is("Identifier") && process.name().as_deref() == Some("process"))
}

fn is_string(node: Node) -> bool {
    node.is("Literal") && node.text("value").is_some()
}

fn is_build_guard(test: Node) -> bool {
    let (Some(left), Some(right)) = (test.node("left"), test.node("right")) else {
        return false;
    };
    test.is("BinaryExpression")
        && test
            .text("operator")
            .is_some_and(|operator| EQUALITY.contains(&operator.as_ref()))
        && ((is_node_env(left) && is_string(right)) || (is_string(left) && is_node_env(right)))
}

fn is_story_function(hook: Node, function: Node, file: &str) -> bool {
    let parent = function.parent();
    let holder = match parent {
        Some(parent) if parent.is("ArrayExpression") => parent.parent(),
        other => other,
    };
    is_story_file(file)
        && key_name(holder).is_some_and(|name| STORY_KEYS.contains(&name.as_str()))
        && guards_up_to(hook, function).is_empty()
        && !exits_before(hook, function)
}

fn is_fixture_use(hook: Node, function: Node) -> bool {
    hook.is("Identifier")
        && hook.name().as_deref() == Some("use")
        && function
            .nodes("params")
            .iter()
            .any(|param| param.is("Identifier") && param.name().as_deref() == Some("use"))
}

fn is_static_hook_method(function: Node) -> bool {
    function.parent().is_some_and(|method| {
        method.is("MethodDefinition")
            && method.flag("static")
            && method.text("kind").as_deref() == Some("method")
            && key_name(Some(method)).is_some_and(|name| is_hook_name(&name))
    })
}

fn is_build_guarded(hook: Node, function: Node) -> bool {
    let tests = guards_up_to(hook, function);
    !tests.is_empty()
        && tests
            .iter()
            .all(|guard| matches!(guard, Guard::Test(test) if is_build_guard(*test)))
        && !exits_before(hook, function)
}

/// The exemption the preset gives a report on `hook`, by the report's message, if any applies.
pub fn exemption(hook: Node, message: &str, file: &str) -> Option<&'static str> {
    let function = hook.ancestors().find(|node| is_function(*node))?;
    if message.contains(OUTSIDE_COMPONENT) {
        if is_story_function(hook, function, file) {
            return Some("story");
        }
        return is_fixture_use(hook, function).then_some("fixture");
    }
    if message.contains(IN_CLASS) {
        return is_static_hook_method(function).then_some("static-method");
    }
    let guarded = message.contains(CONDITIONAL) && !message.contains(EARLY_RETURN) && is_build_guarded(hook, function);
    guarded.then_some("build-guard")
}
