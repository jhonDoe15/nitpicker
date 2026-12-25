//! The pieces of an index bound: the comparison, its operands, the reads it guards and the text tests.
use super::super::guard::{enclosing_unit, escape_text, regex_test, text_of};
use crate::typescript::rules::support::view::Node;

const LENGTH_NAMES: [&str; 3] = ["length", "size", "count"];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Rejecting,
    Accepting,
}

pub struct Bound<'v> {
    pub bound: Node<'v>,
    pub index: String,
    pub owner: String,
}

fn owner_of_length(source: &str, node: Node) -> Option<String> {
    let value = if node.is("CallExpression") && node.list("arguments").is_empty() {
        node.node("callee")?
    } else {
        node
    };
    let property = value
        .node("property")
        .filter(|_| value.is("MemberExpression") && !value.flag("computed"))?;
    if !property.is("Identifier") || !LENGTH_NAMES.contains(&property.name()?.as_ref()) {
        return None;
    }
    let object = value.node("object")?;
    matches!(object.kind(), "Identifier" | "MemberExpression" | "ThisExpression")
        .then(|| text_of(source, object).to_string())
}

fn sides_of<'v>(node: Node<'v>, kind: Kind) -> Option<(Node<'v>, Node<'v>)> {
    let (direct, flipped) = if kind == Kind::Rejecting {
        (">", "<")
    } else {
        ("<=", ">=")
    };
    let operator = node.text("operator")?;
    if operator == direct {
        Some((node.node("left")?, node.node("right")?))
    } else if operator == flipped {
        Some((node.node("right")?, node.node("left")?))
    } else {
        None
    }
}

pub fn bound_of<'v>(source: &str, node: Node<'v>, kind: Kind) -> Option<Bound<'v>> {
    if !node.is("BinaryExpression") {
        return None;
    }
    let (index_side, length_side) = sides_of(node, kind)?;
    let index = index_side
        .is("Identifier")
        .then(|| text_of(source, index_side).to_string())?;
    let owner = owner_of_length(source, length_side)?;
    Some(Bound {
        bound: node,
        index,
        owner,
    })
}

pub fn is_operation(node: Node, operator: &str) -> bool {
    node.is("LogicalExpression") && node.text("operator").as_deref() == Some(operator)
}

/// `chain`: the operands of a run of one logical operator, left to right.
pub fn chain<'v>(node: Node<'v>, operator: &str) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        if is_operation(current, operator) {
            pending.extend(current.node("right"));
            pending.extend(current.node("left"));
        } else {
            found.push(current);
        }
    }
    found
}

fn is_write(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    (parent.is("AssignmentExpression") && parent.node("left") == Some(node))
        || parent.is("UpdateExpression")
        || (parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("delete"))
}

fn is_read(source: &str, node: Node, found: &Bound) -> bool {
    node.is("MemberExpression")
        && node.flag("computed")
        && node
            .node("object")
            .is_some_and(|object| text_of(source, object) == found.owner)
        && node
            .node("property")
            .is_some_and(|property| text_of(source, property) == found.index)
        && !is_write(node)
}

pub fn reads(source: &str, roots: &[Node], found: &Bound) -> bool {
    roots.iter().any(|root| {
        std::iter::once(*root)
            .chain(root.subtree())
            .any(|node| is_read(source, node, found))
    })
}

fn has_pair_check(text: &str, found: &Bound) -> bool {
    let length_of = format!(r"{}\.\w+(?:\(\))?", escape_text(&found.owner));
    let name = escape_text(&found.index);
    let pair = format!(r"{name}\s*(?:>=|<|===)\s*{length_of}|{length_of}\s*(?:<=|>|===)\s*{name}\b");
    regex_test(&pair, "u", text)
}

fn has_move(text: &str, found: &Bound) -> bool {
    let name = escape_text(&found.index);
    let moved = format!(r"(?<!(?:let|const|var)\s)\b{name}\s*(?:=(?!=)|[-+*/]=|\+\+|--)|(?:\+\+|--){name}\b");
    regex_test(&moved, "u", text)
}

pub fn is_paired(source: &str, found: &Bound, node: Node) -> bool {
    has_pair_check(text_of(source, enclosing_unit(node)), found)
}

pub fn is_checked(source: &str, found: &Bound, node: Node) -> bool {
    let text = text_of(source, enclosing_unit(node));
    has_pair_check(text, found) || has_move(text, found)
}
