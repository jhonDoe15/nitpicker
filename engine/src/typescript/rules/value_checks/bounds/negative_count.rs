//! `no-negative-count`: a subtraction passed to `repeat` or `Array` without a non-negative guard. Ported from
//! `no-negative-count.mts`.
use super::guard::{
    escape_text, fill, leaves, math_method_of, own_initializer, regex_test, sole_initializer, text_of, unwrap,
};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-negative-count";
const MESSAGE: &str = "`{{sink}}` throws a `RangeError` for a negative count, and `{{text}}` is negative when the right side is larger; use `Math.max(0, {{text}})`, or guard it with a comparison first.";
const CLAMPING: [&str; 5] = ["max", "min", "round", "floor", "ceil"];

struct Subtraction<'v> {
    node: Node<'v>,
    name: Option<String>,
}

fn find_subtraction(node: Node) -> Option<Node> {
    let mut pending = vec![unwrap(node)];
    while let Some(value) = pending.pop() {
        if value.is("BinaryExpression")
            && value.text("operator").as_deref() == Some("-")
            && value.node("right").is_some_and(|right| !right.is("Literal"))
        {
            return Some(value);
        }
        if value.is("BinaryExpression") && value.text("operator").as_deref() == Some("+") {
            pending.extend(value.node("right").map(unwrap));
            pending.extend(value.node("left").map(unwrap));
        }
    }
    None
}

fn resolve<'v>(scopes: &Scopes<'_, 'v>, argument: Node<'v>) -> Option<Subtraction<'v>> {
    if let Some(node) = find_subtraction(argument) {
        return Some(Subtraction { node, name: None });
    }
    let value = unwrap(argument);
    if !value.is("Identifier") {
        return None;
    }
    let initial = sole_initializer(scopes, value)?;
    let node = find_subtraction(initial)?;
    Some(Subtraction {
        node,
        name: value.name().map(|name| name.into_owned()),
    })
}

fn is_largest(text: &str) -> bool {
    let folded: String = text
        .chars()
        .flat_map(char::to_lowercase)
        .map(|character| if character == '\u{17f}' { 's' } else { character })
        .collect();
    ["max", "largest", "longest", "lengths"]
        .iter()
        .any(|word| folded.contains(word))
}

fn is_clamped<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let mut pending = vec![node];
    let mut at = 0;
    while at < pending.len() && at < 10_000 {
        let value = unwrap(pending[at]);
        at += 1;
        if !value.is("Identifier") {
            return math_method_of(value).is_some_and(|method| CLAMPING.contains(&method.as_str()));
        }
        match own_initializer(scopes, value) {
            Some(init) => pending.push(init),
            None => return false,
        }
    }
    false
}

fn is_computed_limit<'v>(scopes: &Scopes<'_, 'v>, source: &str, node: Node<'v>) -> bool {
    let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
        return false;
    };
    is_largest(text_of(source, left)) || is_clamped(scopes, left) || is_clamped(scopes, right)
}

fn guards(source: &str, test: &str, found: &Subtraction) -> bool {
    if !test.contains(['<', '>']) {
        return false;
    }
    let left = found.node.node("left").map_or("", |left| text_of(source, left));
    let right = found.node.node("right").map_or("", |right| text_of(source, right));
    let both = test.contains(left) && test.contains(right);
    let named = found
        .name
        .as_ref()
        .is_some_and(|name| regex_test(&format!(r"\b{}\b", escape_text(name)), "u", test));
    both || named || test.contains(text_of(source, found.node))
}

fn exits_earlier(source: &str, child: Node, found: &Subtraction) -> bool {
    let Some(parent) = child
        .parent()
        .filter(|parent| parent.is("BlockStatement") || parent.is("Program"))
    else {
        return false;
    };
    let body = parent.nodes("body");
    let end = body
        .iter()
        .position(|statement| *statement == child)
        .unwrap_or(body.len().saturating_sub(1));
    body[..end].iter().any(|statement| {
        statement.is("IfStatement")
            && statement.node("consequent").is_some_and(leaves)
            && statement
                .node("test")
                .is_some_and(|test| guards(source, text_of(source, test), found))
    })
}

fn guards_child(source: &str, child: Node, found: &Subtraction) -> bool {
    let Some(parent) = child.parent() else { return false };
    match parent.kind() {
        "IfStatement" | "ConditionalExpression" => parent
            .node("test")
            .is_some_and(|test| test != child && guards(source, text_of(source, test), found)),
        "LogicalExpression" => {
            parent.node("right") == Some(child)
                && parent
                    .node("left")
                    .is_some_and(|left| guards(source, text_of(source, left), found))
        }
        _ => false,
    }
}

fn is_guarded(source: &str, sink: Node, found: &Subtraction) -> bool {
    std::iter::once(sink)
        .chain(sink.ancestors())
        .any(|child| guards_child(source, child, found) || exits_earlier(source, child, found))
}

fn sink_name(node: Node) -> Option<&'static str> {
    let callee = node.node("callee")?;
    if callee.is("Identifier") && callee.name().as_deref() == Some("Array") {
        return Some("Array");
    }
    let property = callee.node("property")?;
    let repeat = node.is("CallExpression")
        && callee.is("MemberExpression")
        && !callee.flag("computed")
        && property.is("Identifier")
        && property.name().as_deref() == Some("repeat");
    repeat.then_some("repeat")
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let source = context.file.text;
    let mut findings = Vec::new();
    for node in view
        .nodes()
        .filter(|node| node.is("CallExpression") || node.is("NewExpression"))
    {
        let Some(sink) = sink_name(node) else { continue };
        let arguments = node.list("arguments");
        let [Some(argument)] = arguments.as_slice() else {
            continue;
        };
        let Some(found) = resolve(scopes, *argument) else {
            continue;
        };
        if is_computed_limit(scopes, source, found.node) || is_guarded(source, node, &found) {
            continue;
        }
        let message = fill(MESSAGE, &[("sink", sink), ("text", text_of(source, found.node))]);
        findings.push((node.start(), node.end(), message));
    }
    for (start, end, message) in findings {
        context.report_range(RULE, start, Some(end), message);
    }
}
