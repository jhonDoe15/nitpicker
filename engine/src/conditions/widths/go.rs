//! Go's whole numbers: declared names, and the constants that take the type of what they meet.
use super::whole_number;
use crate::conditions::node::{Node, Text, Tree, Width, rebuilt};
use crate::conditions::reading::types::Types;
use crate::typescript::rules::logic_terms::ValueModel;
use rustc_hash::FxHashMap;
use std::sync::Arc;

const ARITHMETIC: [&str; 8] = ["+", "-", "*", "/", "%", "&", "|", "^"];
const COMPARISONS: [&str; 6] = ["<", "<=", ">", ">=", "==", "!="];
const SIZE: Width = Width { bits: 64, signed: true };

pub fn width_of(name: &str) -> Option<Width> {
    let (bits, signed) = match name {
        "int" | "int64" => (64, true),
        "int8" => (8, true),
        "int16" => (16, true),
        "int32" | "rune" => (32, true),
        "uint" | "uint64" | "uintptr" => (64, false),
        "uint8" | "byte" => (8, false),
        "uint16" => (16, false),
        "uint32" => (32, false),
        _ => return None,
    };
    Some(Width { bits, signed })
}

fn tagged(node: Node, width: Option<Width>) -> Node {
    match width {
        Some(_) => Node { width, ..node },
        None => node,
    }
}

fn constant_of(node: &Node) -> Option<i128> {
    if node.is("unary") && node.value_in(&["-", "+"]) {
        let value = constant_of(node.children.first()?)?;
        return Some(if node.value_is("-") { -value } else { value });
    }
    if !node.is_literal("number") || node.width.is_some() {
        return None;
    }
    let text = node.value.as_deref().expect("condition tree: a literal has a value");
    whole_number(text, true).map(|whole| whole.value)
}

fn typed_constant(node: &Node, width: Width) -> Option<Node> {
    let value = constant_of(node).filter(|value| (width.least()..=width.most()).contains(value))?;
    let constant = Node {
        kind: "literal",
        literal: Some("number"),
        value: Some(value.to_string().into()),
        ..node.with(Vec::new())
    };
    Some(tagged(constant, Some(width)))
}

/// The operands with the one width they share, or nothing when they have none or different ones.
fn unified(node: &Node) -> Option<(Width, Vec<Tree>)> {
    let mut widths = node.children.iter().filter_map(|child| child.width);
    let width = widths.next()?;
    if widths.any(|other| other != width) {
        return None;
    }
    let operand = |child: &Tree| match child.width {
        Some(_) => Some(child.clone()),
        None => typed_constant(child, width).map(Arc::new),
    };
    Some((width, node.children.iter().map(operand).collect::<Option<_>>()?))
}

fn typed_binary(node: Node) -> Node {
    let is_arithmetic = node.value_in(&ARITHMETIC);
    if !is_arithmetic && !node.value_in(&COMPARISONS) {
        return node;
    }
    match unified(&node) {
        Some((width, operands)) => tagged(node.with(operands), is_arithmetic.then_some(width)),
        None => node,
    }
}

fn typed_unary(node: Node) -> Node {
    let width = node.first().width.filter(|_| node.value_in(&["-", "+", "~"]));
    tagged(node, width)
}

fn typed_cast(node: Node) -> Node {
    let [of, value, ..] = &node.children[..] else {
        return node;
    };
    let name = of.value.as_deref().filter(|_| of.is("type") && node.value_is("cast"));
    let Some(target) = name.and_then(width_of) else {
        return node;
    };
    if value.width.is_none() {
        return typed_constant(value, target).unwrap_or(node);
    }
    let cast = Node {
        operation: Some("cast"),
        ..node.with(vec![value.clone()])
    };
    tagged(cast, Some(target))
}

pub fn typed(tree: &Tree, types: &Types) -> Tree {
    let widths: FxHashMap<&Text, Width> = types
        .iter()
        .filter_map(|(name, text)| Some((name, width_of(text)?)))
        .collect();
    rebuilt(tree, &mut |node, children| {
        let next = node.with(children);
        Arc::new(match next.kind {
            "name" => {
                let name = next.value.as_ref().filter(|_| next.is_bound());
                let width = name.and_then(|name| widths.get(name)).copied();
                tagged(next, width)
            }
            "binary" => typed_binary(next),
            "unary" => typed_unary(next),
            "expression" => typed_cast(next),
            "call" if next.model == Some(ValueModel::Size) => tagged(next, Some(SIZE)),
            _ => next,
        })
    })
}
