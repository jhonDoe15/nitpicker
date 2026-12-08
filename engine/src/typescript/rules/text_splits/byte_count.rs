//! `no-string-length-as-byte-count`: `string.length` compared with, stepped by or cut at a limit named in bytes.
//! Ported from `no-string-length-as-byte-count.mts` and `string-lengths.mts`, on the path without type answers
//! (the rule runs without types in oxlint, so `valueKind` is always unknown).
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::{defs, member_name, unwrapped};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::urls::values::SPACE;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-string-length-as-byte-count";
const MESSAGE: &str = "`string.length` counts UTF-16 code units, not bytes, so non-ASCII text passes this byte limit or a chunk splits a multi-byte character. Measure with `Buffer.byteLength(text, \"utf8\")` and slice the encoded bytes instead of the string.";
const COMPARISONS: [&str; 8] = ["<", ">", "<=", ">=", "===", "!==", "==", "!="];
const SLICES: [&str; 3] = ["slice", "substring", "substr"];
const MEASURES: [&str; 5] = ["bytelength", "byteoffset", "bytesread", "byteswritten", "bytesreceived"];
const STRING_CALLS: [&str; 5] = ["stringify", "String", "trim", "toString", "toLowerCase"];

static CAMEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-z0-9])([A-Z])").expect("pattern"));
static SEPARATORS: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?:{SPACE}|[_$-])+")).expect("pattern"));

fn is_byte_name(name: Option<String>) -> bool {
    let Some(name) = name else { return false };
    if MEASURES.contains(&name.to_lowercase().as_str()) {
        return false;
    }
    let spaced = CAMEL.replace_all(&name, "$1 $2");
    SEPARATORS.split(&spaced).any(|word| matches!(word.to_lowercase().as_str(), "byte" | "bytes"))
}

/// The terms of a `+`, `-` and `*` expression.
fn leaves(node: Node) -> Vec<Node> {
    let mut pending = vec![node];
    let mut found = Vec::new();
    while let Some(current) = pending.pop() {
        let plain = unwrapped(current);
        if plain.is("BinaryExpression") && matches!(plain.text("operator").as_deref(), Some("+" | "-" | "*")) {
            pending.extend(plain.node("left"));
            pending.extend(plain.node("right"));
        } else {
            found.push(plain);
        }
    }
    found
}

/// `plainName`: an identifier's name, or the property name of a member that is not computed.
fn plain_name(node: Node) -> Option<String> {
    let plain = unwrapped(node);
    if plain.is("Identifier") {
        return plain.name().map(|name| name.into_owned());
    }
    let property = plain.node("property").filter(|_| plain.is("MemberExpression") && !plain.flag("computed"))?;
    property.name().map(|name| name.into_owned())
}

fn has_byte_name(node: Node) -> bool {
    leaves(node).into_iter().any(|leaf| is_byte_name(plain_name(leaf)))
}

fn is_text_literal(node: Node) -> bool {
    let plain = unwrapped(node);
    plain.is("TemplateLiteral") || (plain.is("Literal") && matches!(plain.get("value"), Value::Text(..)))
}

/// typescript-estree drops the parentheses around a type; the engine's view keeps them.
fn unparenthesized(mut node: Node) -> Node {
    while let Some(inner) = node.node("typeAnnotation").filter(|_| node.is("TSParenthesizedType")) {
        node = inner;
    }
    node
}

fn annotated_as_string<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> bool {
    let definitions = defs(scopes, identifier);
    let Some(definition) = definitions.first() else { return false };
    let name = definition.name;
    let annotation = name.node("typeAnnotation").filter(|_| name.is("Identifier")).and_then(|annotation| annotation.node("typeAnnotation")).map(unparenthesized);
    if let Some(annotation) = annotation {
        return annotation.is("TSStringKeyword");
    }
    let declarator = definition.node;
    declarator.is("VariableDeclarator") && declarator.node("init").is_some_and(is_text_literal)
}

fn is_text<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let plain = unwrapped(node);
    if plain.is("Identifier") {
        return annotated_as_string(scopes, plain);
    }
    if plain.is("CallExpression") {
        let name = plain.node("callee").and_then(plain_name);
        return name.is_some_and(|name| STRING_CALLS.contains(&name.as_str()));
    }
    is_text_literal(plain)
}

fn has_text_length<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    leaves(node).into_iter().any(|leaf| {
        leaf.is("MemberExpression") && member_name(leaf).as_deref() == Some("length") && leaf.node("object").is_some_and(|object| is_text(scopes, object))
    })
}

fn is_comparison(node: Node) -> bool {
    node.is("BinaryExpression") && node.text("operator").is_some_and(|operator| COMPARISONS.contains(&operator.as_ref()))
}

fn compares_length_to_bytes<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else { return false };
    is_comparison(node) && ((has_text_length(scopes, left) && has_byte_name(right)) || (has_text_length(scopes, right) && has_byte_name(left)))
}

fn steps_by_bytes<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let update = node.node("update").filter(|update| update.is("AssignmentExpression") && update.text("operator").as_deref() == Some("+="));
    let Some(test) = node.node("test").filter(|test| is_comparison(*test)) else { return false };
    update.and_then(|update| update.node("right")).is_some_and(has_byte_name)
        && [test.node("left"), test.node("right")].into_iter().flatten().any(|side| has_text_length(scopes, side))
}

fn slices_by_bytes<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let Some(callee) = node.node("callee").map(unwrapped).filter(|callee| callee.is("MemberExpression")) else { return false };
    member_name(callee).is_some_and(|name| SLICES.contains(&name.as_str()))
        && callee.node("object").is_some_and(|object| is_text(scopes, object))
        && node.nodes("arguments").into_iter().any(|argument| !argument.is("SpreadElement") && has_byte_name(argument))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let found: Vec<(u32, u32)> = view
        .nodes()
        .filter(|node| match node.kind() {
            "BinaryExpression" => compares_length_to_bytes(scopes, *node),
            "ForStatement" => steps_by_bytes(scopes, *node),
            "CallExpression" => slices_by_bytes(scopes, *node),
            _ => false,
        })
        .map(|node| (node.start(), node.end()))
        .collect();
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
