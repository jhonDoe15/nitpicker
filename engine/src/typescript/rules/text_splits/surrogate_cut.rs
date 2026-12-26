//! `no-surrogate-splitting-cut`: text cut to a length-guarded bound in UTF-16 code units, where the cut can split a
//! surrogate pair. Ported from `no-surrogate-splitting-cut.mts` and `length-guards.mts`.
//! Where no type is known, only a cut joined with an ellipsis counts as a cut of text.
use super::{is_number, plain_member, scope_text, source};
use crate::typescript::rules::Context;
use crate::typescript::rules::queries::js_patterns::{Folded, js_pattern};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::urls::values::{SPACE, quasi_text, string_value};
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-surrogate-splitting-cut";
const MESSAGE: &str = "This cuts text at a length counted in UTF-16 code units, so a cut between the two halves of a surrogate pair (an emoji, many CJK characters) leaves a lone surrogate that renders as a replacement character and fails strict UTF-8 encoding. Cut on code points (`Array.from(text).slice(0, max).join(\"\")`) or on grapheme clusters with `Intl.Segmenter`, or step back over a high surrogate before cutting. Text that is ASCII by construction (ids, hashes, base64) is fine.";
const CUTS: [&str; 3] = ["slice", "substring", "substr"];
const OVER: [&str; 2] = [">", ">="];
const UNDER: [&str; 2] = ["<", "<="];
const MAX_FIRST_CHARACTERS: f64 = 1.0;

static CODE_POINT_AWARE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Surrogate|charCodeAt|codePointAt|0x[dD][89a-fA-F]|\\u[dD][89a-fA-F]|Segmenter|Array\.from|\[\.\.\.")
        .expect("pattern")
});
static ASCII_NAME: LazyLock<Regex> =
    LazyLock::new(|| js_pattern(r"hash|hex|base64|uuid|sha\d*|digest|slug|token|\bid\b|Id\b", true));
static ELLIPSIS_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:\.{3}|…)").expect("pattern"));
static ELLIPSIS_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\.{3}|…)$").expect("pattern"));
static NUMERIC_TEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[+-]?(?:Infinity|(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)$").expect("pattern")
});
static SPACE_EDGES: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("^{SPACE}+|{SPACE}+$")).expect("pattern"));

/// `Number(text)`.
fn text_number(text: &str) -> f64 {
    let trimmed = SPACE_EDGES.replace_all(text, "");
    if trimmed.is_empty() {
        return 0.0;
    }
    let radix = [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)]
        .into_iter()
        .find(|(prefix, _)| trimmed.starts_with(prefix));
    if let Some((prefix, radix)) = radix {
        let digits = &trimmed[prefix.len()..];
        let valid = !digits.is_empty() && digits.chars().all(|digit| digit.is_digit(radix));
        return if valid {
            digits.chars().fold(0.0, |total, digit| {
                total * f64::from(radix) + f64::from(digit.to_digit(radix).unwrap_or(0))
            })
        } else {
            f64::NAN
        };
    }
    if !NUMERIC_TEXT.is_match(&trimmed) {
        return f64::NAN;
    }
    trimmed.replace("Infinity", "inf").parse().unwrap_or(f64::NAN)
}

/// `Number(literal.value)`.
fn literal_number(literal: Node) -> f64 {
    if literal.get("regex") != Value::Null {
        return f64::NAN;
    }
    if literal.get("bigint") != Value::Null {
        return literal
            .text("bigint")
            .and_then(|digits| digits.parse::<f64>().ok())
            .unwrap_or(f64::NAN);
    }
    match literal.get("value") {
        Value::Number(number) => number,
        Value::Bool(flag) => f64::from(u8::from(flag)),
        Value::Text(..) => text_number(&string_value(Some(literal)).unwrap_or_default()),
        _ => 0.0,
    }
}

/// `cutCall`: `text.slice(0, end)` and its kin, with an end that is not one character or a negative offset.
fn cut_call(node: Node) -> Option<(Node, Node)> {
    let (receiver, name) = node.node("callee").and_then(plain_member)?;
    let arguments = node.list("arguments");
    let [Some(start), Some(end)] = arguments.as_slice() else {
        return None;
    };
    let short = end.is("Literal") && literal_number(*end) <= MAX_FIRST_CHARACTERS;
    let cut = CUTS.contains(&name.as_str())
        && is_number(Some(*start), 0.0)
        && !end.is("SpreadElement")
        && !end.is("UnaryExpression")
        && !short;
    cut.then_some((receiver, *end))
}

fn is_ellipsis_joined(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("BinaryExpression") && parent.text("operator").as_deref() == Some("+") {
        let other = if parent.node("left") == Some(node) {
            parent.node("right")
        } else {
            parent.node("left")
        };
        let text = other.filter(|other| other.is("Literal") && matches!(other.get("value"), Value::Text(..)));
        return text
            .and_then(|text| string_value(Some(text)))
            .is_some_and(|text| ELLIPSIS_START.is_match(&text));
    }
    parent.is("TemplateLiteral")
        && (0..parent.list("quasis").len()).any(|index| {
            let cooked = quasi_text(parent, index);
            ELLIPSIS_START.is_match(&cooked) || ELLIPSIS_END.is_match(&cooked)
        })
}

/// The bound a guard compares `receiver.length` with, when the comparison goes the way of `operators`.
fn operand_bound(context: &Context, test: Node, receiver: &str, operators: &[&str]) -> Option<String> {
    if !test.is("BinaryExpression") {
        return None;
    }
    let length_of = |side: Option<Node>| {
        side.and_then(plain_member)
            .is_some_and(|(object, name)| name == "length" && source(context, object) == receiver)
    };
    let operator = test.text("operator").unwrap_or_default();
    let flipped = match operator.as_ref() {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        ">=" => "<=",
        _ => "",
    };
    if length_of(test.node("left")) && operators.contains(&operator.as_ref()) {
        return test.node("right").map(|right| source(context, right).to_string());
    }
    (length_of(test.node("right")) && operators.contains(&flipped))
        .then(|| test.node("left").map(|left| source(context, left).to_string()))
        .flatten()
}

fn operands(root: Node) -> Vec<Node> {
    let mut pending = vec![root];
    let mut found = Vec::new();
    while let Some(node) = pending.pop() {
        let join = (node.is("LogicalExpression") || node.is("BinaryExpression"))
            && node.text("operator").as_deref() == Some("&&");
        if join {
            pending.extend(node.node("left"));
            pending.extend(node.node("right"));
        } else {
            found.push(node);
        }
    }
    found.sort_by_key(Node::start);
    found
}

fn compared_bound(context: &Context, test: Node, receiver: &str, operators: &[&str]) -> Option<String> {
    operands(test)
        .into_iter()
        .find_map(|operand| operand_bound(context, operand, receiver, operators))
}

fn guard_test<'v>(ancestor: Node<'v>, node: Node) -> Option<Node<'v>> {
    let holds = |field: &str| ancestor.node(field).is_some_and(|part| part.contains(node));
    if (ancestor.is("IfStatement") || ancestor.is("ConditionalExpression")) && holds("consequent") {
        return ancestor.node("test");
    }
    (ancestor.is("LogicalExpression") && ancestor.text("operator").as_deref() == Some("&&") && holds("right"))
        .then(|| ancestor.node("left"))
        .flatten()
}

fn leaves_block(node: Node) -> bool {
    let mut current = node;
    loop {
        if current.is("ReturnStatement") || current.is("ThrowStatement") {
            return true;
        }
        match current
            .nodes("body")
            .last()
            .copied()
            .filter(|_| current.is("BlockStatement"))
        {
            Some(last) => current = last,
            None => return false,
        }
    }
}

/// `guardBound`: the bound of an enclosing `length >` guard, or of an earlier `length <` guard that returns.
fn guard_bound(context: &Context, node: Node, receiver: &str) -> Option<String> {
    let enclosing = node.ancestors().find_map(|ancestor| {
        guard_test(ancestor, node).and_then(|test| compared_bound(context, test, receiver, &OVER))
    });
    enclosing.or_else(|| {
        node.ancestors()
            .filter(|ancestor| ancestor.is("BlockStatement") || ancestor.is("Program"))
            .find_map(|ancestor| {
                let statements = ancestor.nodes("body");
                let index = statements
                    .iter()
                    .position(|statement| statement.contains(node))
                    .unwrap_or(0);
                statements[..index].iter().find_map(|statement| {
                    let leaving = statement.is("IfStatement") && statement.node("consequent").is_some_and(leaves_block);
                    if leaving {
                        statement
                            .node("test")
                            .and_then(|test| compared_bound(context, test, receiver, &UNDER))
                    } else {
                        None
                    }
                })
            })
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some((cut, end)) = cut_call(node) else { continue };
        let receiver = source(context, cut);
        let Some(bound) = guard_bound(context, node, receiver) else {
            continue;
        };
        let ascii = ASCII_NAME.is_match(&Folded::of(receiver).text);
        let is_text = || {
            scopes
                .ask(|types| types.is_present_text(cut))
                .unwrap_or_else(|| is_ellipsis_joined(node))
        };
        if source(context, end).contains(&bound)
            && !ascii
            && !CODE_POINT_AWARE.is_match(scope_text(context, node))
            && is_text()
        {
            found.push((node.start(), node.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
