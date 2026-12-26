//! `no-nan-only-check`: `isNaN` alone on a parsed or computed number. Ported from `no-nan-only-check.mts`.
use super::guard::{escape_text, fill, node_text, regex_test, sole_initializer, text_of, unwrap};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;

const RULE: &str = "no-nan-only-check";
const MESSAGE: &str = "`isNaN` lets `Infinity` and `-Infinity` through (`Number(\"1e309\")`, `x / 0` and `Number(\"Infinity\")` all pass it), so the value goes on as a limit, an amount or `null` in JSON; check `Number.isFinite({{name}})` instead.";
const GUARD_PARENTS: [&str; 6] = [
    "IfStatement",
    "ConditionalExpression",
    "ReturnStatement",
    "WhileStatement",
    "VariableDeclarator",
    "ArrowFunctionExpression",
];
const FINITE_CHECK: [&str; 7] = [
    "isFinite",
    "Infinity",
    "parseInt",
    "Math.min(",
    "Math.max(",
    "Number.isInteger",
    "Number.isSafeInteger",
];

fn named(node: Node, name: &str) -> bool {
    node.is("Identifier") && node.name().as_deref() == Some(name)
}

fn nan_argument(node: Node) -> Option<Node> {
    let callee = node.node("callee")?;
    let global = named(callee, "isNaN");
    let member = callee.is("MemberExpression")
        && callee.node("object").is_some_and(|object| named(object, "Number"))
        && callee.node("property").is_some_and(|property| named(property, "isNaN"));
    let arguments = node.list("arguments");
    match arguments.as_slice() {
        [Some(argument)] if global || member => Some(*argument),
        _ => None,
    }
}

fn is_date_cast(node: Node) -> bool {
    node.is("TSAsExpression")
        && node.node("typeAnnotation").is_some_and(|annotation| {
            annotation.is("TSTypeReference") && annotation.node("typeName").is_some_and(|name| named(name, "Date"))
        })
}

fn probed_name(node: Node) -> Option<String> {
    let value = unwrap(node);
    let inner = if value.is("UnaryExpression") && value.text("operator").as_deref() == Some("+") {
        value.node("argument")
    } else if value.is("CallExpression") && value.list("arguments").len() == 1 {
        value.list("arguments").first().copied().flatten()
    } else {
        Some(value)
    };
    inner
        .filter(|inner| inner.is("Identifier"))
        .and_then(|inner| inner.name().map(Cow::into_owned))
}

fn enclosing_function(node: Node) -> Node {
    let mut current = node;
    loop {
        if current.is("Program") {
            return current;
        }
        match current.parent() {
            Some(parent) if is_function(parent) => return parent,
            Some(parent) => current = parent,
            None => return current,
        }
    }
}

fn is_filter_probe(node: Node) -> bool {
    let Some(name) = probed_name(node) else { return false };
    let callback = enclosing_function(node);
    let parameters = callback.list("params");
    let first_is_name = matches!(
        parameters.first(),
        Some(Some(first)) if first.is("Identifier") && first.name().as_deref() == Some(name.as_str())
    );
    let Some(call) = callback.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    callback.is("ArrowFunctionExpression")
        && first_is_name
        && matches!(call.list("arguments").first(), Some(Some(first)) if *first == callback)
        && call
            .node("callee")
            .and_then(|callee| callee.node("property"))
            .is_some_and(|property| named(property, "filter"))
        && call.node("callee").is_some_and(|callee| callee.is("MemberExpression"))
}

fn is_parse(node: Node) -> bool {
    let Some(callee) = node.node("callee") else {
        return false;
    };
    if callee.is("Identifier") {
        return matches!(callee.name().as_deref(), Some("Number" | "parseFloat"));
    }
    callee.is("MemberExpression")
        && callee.node("object").is_some_and(|object| named(object, "Number"))
        && callee
            .node("property")
            .is_some_and(|property| named(property, "parseFloat"))
}

fn is_nonzero_number(node: Node) -> bool {
    if !node.is("Literal") {
        return false;
    }
    match node.get("value") {
        Value::Number(number) => number != 0.0,
        Value::Null => {
            node.get("bigint") == Value::Null
                && node.get("regex") == Value::Null
                && node
                    .text("raw")
                    .is_some_and(|raw| raw.starts_with(|first: char| first.is_ascii_digit() || first == '.'))
        }
        _ => false,
    }
}

fn can_be_infinite(node: Node) -> bool {
    let value = unwrap(node);
    if value.is("CallExpression") {
        return is_parse(value);
    }
    if value.is("UnaryExpression") {
        return value.text("operator").as_deref() == Some("+")
            && value
                .node("argument")
                .is_some_and(|argument| !argument.is("Literal") && !is_date_cast(argument));
    }
    if !value.is("BinaryExpression") {
        return false;
    }
    let (Some(left), Some(right)) = (value.node("left"), value.node("right")) else {
        return false;
    };
    match value.text("operator").as_deref() {
        Some("/") => !is_nonzero_number(right),
        Some("*" | "**") => !left.is("Literal") && !right.is("Literal"),
        _ => false,
    }
}

fn is_guard_position(node: Node) -> bool {
    let mut top = node;
    while let Some(above) = top.parent() {
        let climbs = (above.is("UnaryExpression") && above.text("operator").as_deref() == Some("!"))
            || above.is("LogicalExpression");
        if !climbs {
            break;
        }
        top = above;
    }
    let Some(parent) = top.parent().filter(|parent| GUARD_PARENTS.contains(&parent.kind())) else {
        return false;
    };
    !(matches!(
        parent.kind(),
        "IfStatement" | "ConditionalExpression" | "WhileStatement"
    ) && parent.node("test") != Some(top))
}

fn is_bounded(text: &str, name: &str) -> bool {
    let escaped = escape_text(name);
    regex_test(&format!(r"\b{escaped}\b\s*[<>]|[<>]=?\s*{escaped}\b"), "u", text)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let source = context.file.text;
    let mut findings = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(argument) = nan_argument(node) else { continue };
        if !is_guard_position(node) {
            continue;
        }
        let from = if argument.is("Identifier") {
            sole_initializer(scopes, argument)
        } else {
            Some(argument)
        };
        let Some(from) = from else { continue };
        if !can_be_infinite(from) || is_filter_probe(argument) {
            continue;
        }
        let text = node_text(source, enclosing_function(node));
        let name = text_of(source, argument);
        let checked = FINITE_CHECK.iter().any(|word| text.contains(word))
            || (argument.is("Identifier") && is_bounded(text, name));
        if !checked {
            findings.push((node.start(), node.end(), fill(MESSAGE, &[("name", name)])));
        }
    }
    for (start, end, message) in findings {
        context.report_range(RULE, start, Some(end), message);
    }
}
