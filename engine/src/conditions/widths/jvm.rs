//! Java's and Kotlin's whole numbers: declared names, literals, and the operations between them.
use super::{Label, whole_number};
use crate::conditions::node::{Node, Text, Tree, literal, rebuilt};
use crate::conditions::reading::models::is_math;
use crate::conditions::reading::types::{Types, without_mark};
use crate::near::findings::literals::plain_char;
use crate::typescript::rules::logic_terms::ValueModel;
use rustc_hash::FxHashMap;
use std::sync::Arc;

const ARITHMETIC: [&str; 8] = ["+", "-", "*", "/", "%", "&", "|", "^"];

fn label_of_type(text: &str, kotlin: bool) -> Option<Label> {
    Label::of_type(without_mark(text).trim()).filter(|label| !(kotlin && *label == Label::Char))
}

fn label_of(node: &Node) -> Option<Label> {
    node.width.and_then(Label::of)
}

fn tagged(node: Node, label: Option<Label>) -> Node {
    match label {
        Some(label) => Node {
            width: Some(label.width()),
            ..node
        },
        None => node,
    }
}

fn number(text: &str) -> Option<(Label, i128)> {
    let bare = text.strip_suffix(['l', 'L']).unwrap_or(text);
    let label = if bare.len() < text.len() {
        Label::Long
    } else {
        Label::Int
    };
    let whole = whole_number(bare, false)?;
    let width = label.width();
    let most = if whole.radix {
        (1 << width.bits) - 1
    } else {
        width.most() + 1
    };
    (whole.value <= most).then_some((label, whole.value))
}

fn escaped(text: &str) -> Option<u32> {
    if let Some(code) = text.strip_prefix("\\u").filter(|code| code.len() == 4) {
        let is_hex = code.bytes().all(|byte| byte.is_ascii_hexdigit());
        return is_hex.then(|| u32::from_str_radix(code, 16).ok()).flatten();
    }
    Some(match text {
        "\\n" => 10,
        "\\t" => 9,
        "\\r" => 13,
        "\\b" => 8,
        "\\f" => 12,
        "\\0" => 0,
        "\\'" => 39,
        "\\\\" => 92,
        "\\\"" => 34,
        _ => return None,
    })
}

fn char_code(text: &str) -> Option<u32> {
    plain_char(text).or_else(|| escaped(text.strip_prefix('\'')?.strip_suffix('\'')?))
}

fn typed_literal(node: Node, kotlin: bool) -> Node {
    let value = || node.value.as_deref().expect("condition tree: a literal has a value");
    let found = match node.literal {
        Some("number") => number(value()).map(|(label, value)| (label, value.to_string())),
        Some("char") if !kotlin => char_code(value()).map(|code| (Label::Char, code.to_string())),
        _ => None,
    };
    let Some((label, value)) = found else { return node };
    let node = Node {
        literal: Some("number"),
        value: Some(value.into()),
        ..node
    };
    tagged(node, Some(label))
}

fn typed_binary(node: Node) -> Node {
    let [Some(left), Some(right), ..] = [0, 1].map(|side| node.children.get(side).and_then(|child| label_of(child)))
    else {
        return node;
    };
    if node.value_in(&ARITHMETIC) {
        return tagged(node, Some(left.promoted(right)));
    }
    let is_shift = node.value_in(&["<<", ">>", ">>>"]);
    tagged(node, is_shift.then(|| left.promoted(Label::Int)))
}

fn typed_unary(node: Node) -> Node {
    let label = label_of(node.first()).filter(|_| node.value_in(&["-", "+", "~"]));
    tagged(node, label.map(|label| label.promoted(Label::Int)))
}

/// `Integer.MAX_VALUE` and the like as the number it is.
fn limit(node: &Node) -> Option<Node> {
    let owner = node.first();
    let most = match node.value.as_deref()? {
        "MAX_VALUE" => true,
        "MIN_VALUE" => false,
        _ => return None,
    };
    let label = match owner.value.as_deref().filter(|_| owner.is_name("free"))? {
        "Integer" | "Int" => Label::Int,
        "Long" => Label::Long,
        "Short" => Label::Short,
        "Byte" => Label::Byte,
        _ => return None,
    };
    let width = label.width();
    let value = if most { width.most() } else { width.least() };
    let node = Node {
        text: node.text.clone(),
        start: node.start,
        end: node.end,
        ..literal("number", &value.to_string())
    };
    Some(tagged(node, Some(label)))
}

fn typed_member(node: Node) -> Node {
    if let Some(limit) = limit(&node) {
        return limit;
    }
    let is_size = node.model == Some(ValueModel::Size);
    tagged(node, is_size.then_some(Label::Int))
}

fn conversion(callee: &Node) -> Option<Label> {
    Some(match callee.value.as_deref().filter(|_| callee.is("member"))? {
        "toInt" => Label::Int,
        "toLong" => Label::Long,
        "toShort" => Label::Short,
        "toByte" => Label::Byte,
        _ => return None,
    })
}

fn typed_call(node: Node) -> Node {
    if matches!(node.model, Some(ValueModel::Size | ValueModel::Index)) {
        return tagged(node, Some(Label::Int));
    }
    let callee = node.first().clone();
    let arguments = &node.children[1..];
    if arguments.is_empty()
        && let Some(target) = conversion(&callee)
    {
        if label_of(callee.first()).is_none() {
            return node;
        }
        return tagged(
            Node {
                operation: Some("cast"),
                ..node
            },
            Some(target),
        );
    }
    let labels: Option<Vec<Label>> = arguments.iter().map(|argument| label_of(argument)).collect();
    match (callee.value.as_deref(), labels.as_deref()) {
        (Some("abs"), Some([only])) if is_math(&callee) => {
            let label = only.promoted(Label::Int);
            tagged(
                Node {
                    operation: Some("abs"),
                    ..node
                },
                Some(label),
            )
        }
        (Some("min" | "max"), Some([left, right])) if is_math(&callee) => tagged(node, Some(left.promoted(*right))),
        _ => node,
    }
}

fn typed_cast(node: Node, kotlin: bool) -> Node {
    let [of, value, ..] = &node.children[..] else {
        return node;
    };
    let text = of.value.as_deref().filter(|_| of.is("type") && node.value_is("cast"));
    let Some(label) = text.and_then(|text| label_of_type(text, kotlin)) else {
        return node;
    };
    if label_of(value).is_none() {
        return node;
    }
    let node = Node {
        operation: Some("cast"),
        ..node.with(vec![value.clone()])
    };
    tagged(node, Some(label))
}

pub fn typed(tree: &Tree, types: &Types, kotlin: bool) -> Tree {
    let labels: FxHashMap<&Text, Label> = types
        .iter()
        .filter_map(|(name, text)| Some((name, label_of_type(text, kotlin)?)))
        .collect();
    rebuilt(tree, &mut |node, children| {
        let next = node.with(children);
        Arc::new(match next.kind {
            "name" => {
                let label = next.value.as_ref().filter(|_| next.is_bound());
                let label = label.and_then(|name| labels.get(name)).copied();
                tagged(next, label)
            }
            "literal" => typed_literal(next, kotlin),
            "binary" => typed_binary(next),
            "unary" => typed_unary(next),
            "member" => typed_member(next),
            "call" => typed_call(next),
            "expression" => typed_cast(next, kotlin),
            _ => next,
        })
    })
}
