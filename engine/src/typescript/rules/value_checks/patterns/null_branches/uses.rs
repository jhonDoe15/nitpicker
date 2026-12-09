//! `later-use.mts`, `uses/use-kinds.mts` and `uses/use-text.mts`: the first later use of the key.
use super::calls::text_of;
use super::targets::{collect_nodes, mentions, nodes_within, target_key};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const ASSERTIONS: [&str; 5] = ["assert", "assert.ok", "invariant", "expect", "ok"];
const MAX_SHOWN: usize = 40;

pub struct UseScan<'a> {
    pub key: &'a str,
    pub callees: &'a HashSet<String>,
    pub source: &'a str,
}

fn is_check(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if matches!(parent.kind(), "UnaryExpression" | "BinaryExpression" | "LogicalExpression") {
        return true;
    }
    if parent.is("MemberExpression") {
        return parent.flag("optional") && parent.node("object") == Some(node);
    }
    parent.node("test") == Some(node)
        || (parent.is("SwitchStatement") && parent.node("discriminant") == Some(node))
        || (parent.is("CallExpression") && parent.node("callee") != Some(node) && parent.nodes("arguments").len() == 1)
}

fn guard_test(node: Node) -> Option<Node> {
    match node.kind() {
        "SwitchStatement" => node.node("discriminant"),
        "LogicalExpression" => node.node("left"),
        "IfStatement" | "ConditionalExpression" | "WhileStatement" | "DoWhileStatement" | "ForStatement" => node.node("test"),
        _ => None,
    }
}

fn stops_here(node: Node, scan: &UseScan) -> bool {
    if let Some(guarded) = guard_test(node) {
        return nodes_within(guarded).into_iter().any(|inner| target_key(inner).as_deref() == Some(scan.key) && is_check(inner));
    }
    node.is("CallExpression")
        && node.node("callee").is_some_and(|callee| ASSERTIONS.contains(&text_of(scan.source, callee)))
        && node.nodes("arguments").iter().any(|argument| mentions(*argument, scan.key))
}

fn is_called_function(node: Node) -> bool {
    node.parent().is_some_and(|parent| parent.is("CallExpression") && parent.node("callee") == Some(node))
}

fn in_order(root: Node) -> Vec<Node> {
    let mut nodes = collect_nodes(root, is_called_function);
    nodes.sort_by(|left, right| left.start().cmp(&right.start()).then(right.end().cmp(&left.end())));
    nodes
}

fn is_pattern(node: Node) -> bool {
    node.is("ObjectPattern") || node.is("ArrayPattern")
}

fn rebinds(node: Node, key: &str) -> bool {
    if !node.is("AssignmentExpression") {
        return false;
    }
    let Some(left) = node.node("left") else { return false };
    if is_pattern(left) { mentions(left, key) } else { target_key(left).as_deref() == Some(key) }
}

fn is_dereference(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    match parent.kind() {
        "MemberExpression" => parent.node("object") == Some(node) && !parent.flag("optional"),
        "SpreadElement" => parent.parent().is_none_or(|grand| !grand.is("ObjectExpression")),
        "ForOfStatement" => parent.node("right") == Some(node),
        "VariableDeclarator" => parent.node("init") == Some(node) && parent.node("id").is_some_and(is_pattern),
        "AssignmentExpression" => parent.node("right") == Some(node) && parent.node("left").is_some_and(is_pattern),
        _ => false,
    }
}

fn is_boundary(kind: &str) -> bool {
    kind.ends_with("Statement") || kind.ends_with("Declaration") || kind.ends_with("Declarator") || kind == "Program" || kind.contains("Function")
}

fn is_passed_on(node: Node, scan: &UseScan) -> bool {
    let mut child = node;
    while let Some(parent) = child.parent().filter(|parent| !is_boundary(parent.kind())) {
        let is_call = parent.is("CallExpression") || parent.is("NewExpression");
        if is_call
            && parent.nodes("arguments").contains(&child)
            && parent.node("callee").is_some_and(|callee| scan.callees.contains(text_of(scan.source, callee)))
        {
            return true;
        }
        child = parent;
    }
    false
}

fn is_use(node: Node, scan: &UseScan) -> bool {
    target_key(node).as_deref() == Some(scan.key) && (is_dereference(node) || is_passed_on(node, scan))
}

pub fn first_use<'v>(statements: &[Node<'v>], scan: &UseScan) -> Option<Node<'v>> {
    let mut settled_at = u32::MAX;
    let mut settled = false;
    for statement in statements {
        for node in in_order(*statement) {
            if (settled && node.start() >= settled_at) || stops_here(node, scan) {
                return None;
            }
            if is_use(node, scan) {
                return Some(node);
            }
            if rebinds(node, scan.key) {
                settled_at = node.end();
                settled = true;
            }
        }
    }
    None
}

fn is_js_space(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub fn use_text(node: Node, source: &str) -> String {
    let parent = node.parent();
    let call = parent.filter(|parent| parent.is("MemberExpression")).and_then(|parent| parent.parent().filter(|grand| grand.is("CallExpression") && grand.node("callee") == Some(parent)));
    let expression = call.or(parent).unwrap_or(node);
    let text = if expression.is("ForOfStatement") {
        format!("for (\u{2026} of {})", text_of(source, node))
    } else {
        let mut out = String::new();
        let mut in_space = false;
        for character in text_of(source, expression).chars() {
            if is_js_space(character) {
                if !in_space {
                    out.push(' ');
                }
                in_space = true;
            } else {
                out.push(character);
                in_space = false;
            }
        }
        out
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() > MAX_SHOWN { format!("{}...", String::from_utf16_lossy(&units[..MAX_SHOWN])) } else { text }
}
