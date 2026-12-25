//! esquery 1.7.0's `generateMatcher`, with the options oxlint passes: its visitor keys, and its own class matcher.
use super::values::{Got, at_most, below, get_path, kind_of, of_value, seen_parent, step, text_of, to_js, typed};
use super::{AttrOp, AttrValue, Op, Sel, Unanswered, children, keys};
use crate::typescript::js_regex::JsRegex;
use crate::typescript::rules::support::static_value::Js;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;
use std::rc::Rc;

type Answer = Result<bool, Unanswered>;

pub fn matches(sel: &Sel, node: Node, ancestry: &[Node]) -> Answer {
    Ok(match sel {
        Sel::Wildcard => true,
        Sel::Identifier(name) => name.to_lowercase() == node.kind().to_lowercase(),
        Sel::ExactNode => ancestry.is_empty(),
        Sel::Field(name) => {
            let path: Vec<&str> = name.split('.').collect();
            ancestry
                .get(path.len() - 1)
                .is_some_and(|ancestor| in_path(node, &Got::Node(*ancestor), &path))
        }
        Sel::Matches(list) => any(list, node, ancestry)?,
        Sel::Compound(list) => {
            for inner in list {
                if !matches(inner, node, ancestry)? {
                    return Ok(false);
                }
            }
            true
        }
        Sel::Not(list) => !any(list, node, ancestry)?,
        Sel::Has(list) => has(list, node)?,
        Sel::Binary { op, left, right } => binary(*op, left, right, node, ancestry)?,
        Sel::Attribute { name, op, value } => attribute(name, *op, value.as_ref(), node)?,
        Sel::Nth { index, last } => nth_child(node, ancestry, if *last { -index } else { *index }),
        Sel::Class(name) => class(&name.to_lowercase(), node),
    })
}

fn any(list: &[Sel], node: Node, ancestry: &[Node]) -> Answer {
    for inner in list {
        if matches(inner, node, ancestry)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn in_path(node: Node, current: &Got, path: &[&str]) -> bool {
    let mut current = current.clone();
    for (at, key) in path.iter().enumerate() {
        if matches!(current, Got::Null | Got::Undefined) {
            return false;
        }
        let field = step(&current, key);
        if let Got::List(view, items) = field {
            return items
                .iter()
                .any(|item| in_path(node, &of_value(view, *item), &path[at + 1..]));
        }
        current = field;
    }
    matches!(current, Got::Node(found) if found == node)
}

/// `:has(...)`: estraverse from the node itself down by the visitor keys, each node with the ancestors below `node`.
fn has(list: &[Sel], root: Node) -> Answer {
    let mut pending: Vec<(Node, Vec<Node>)> = vec![(root, Vec::new())];
    while let Some((node, ancestry)) = pending.pop() {
        if any(list, node, &ancestry)? {
            return Ok(true);
        }
        let mut inner = vec![node];
        inner.extend(ancestry.iter().copied());
        pending.extend(children(node).into_iter().rev().map(|child| (child, inner.clone())));
    }
    Ok(false)
}

fn binary(op: Op, left: &(Sel, bool), right: &(Sel, bool), node: Node, ancestry: &[Node]) -> Answer {
    Ok(match op {
        Op::Child => {
            !ancestry.is_empty() && matches(&right.0, node, ancestry)? && matches(&left.0, ancestry[0], &ancestry[1..])?
        }
        Op::Descendant => {
            if !matches(&right.0, node, ancestry)? {
                return Ok(false);
            }
            for at in 0..ancestry.len() {
                if matches(&left.0, ancestry[at], &ancestry[at + 1..])? {
                    return Ok(true);
                }
            }
            false
        }
        Op::Sibling => {
            (matches(&right.0, node, ancestry)? && sibling(node, &left.0, ancestry, true)?)
                || (left.1 && matches(&left.0, node, ancestry)? && sibling(node, &right.0, ancestry, false)?)
        }
        Op::Adjacent => {
            (matches(&right.0, node, ancestry)? && adjacent(node, &left.0, ancestry, true)?)
                || (right.1 && matches(&left.0, node, ancestry)? && adjacent(node, &right.0, ancestry, false)?)
        }
    })
}

/// The lists of the parent's visitor keys that hold `node`, with where it stands in each.
fn places<'v>(node: Node<'v>, parent: Node<'v>) -> Vec<(Vec<Option<Node<'v>>>, usize)> {
    let Some(names) = keys::keys(parent.kind()) else {
        return Vec::new();
    };
    names
        .iter()
        .filter_map(|name| match step(&Got::Node(parent), name) {
            Got::List(view, items) => {
                let list: Vec<Option<Node>> = items.iter().map(|item| typed(view, *item)).collect();
                let at = list.iter().position(|item| *item == Some(node))?;
                Some((list, at))
            }
            _ => None,
        })
        .collect()
}

fn sibling(node: Node, sel: &Sel, ancestry: &[Node], before: bool) -> Answer {
    let Some(parent) = ancestry.first() else {
        return Ok(false);
    };
    for (list, at) in places(node, *parent) {
        let range = if before { 0..at } else { at + 1..list.len() };
        for item in list[range].iter().flatten() {
            if matches(sel, *item, ancestry)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn adjacent(node: Node, sel: &Sel, ancestry: &[Node], before: bool) -> Answer {
    let Some(parent) = ancestry.first() else {
        return Ok(false);
    };
    for (list, at) in places(node, *parent) {
        let next = if before { at.checked_sub(1) } else { Some(at + 1) };
        if let Some(Some(item)) = next.and_then(|next| list.get(next))
            && matches(sel, *item, ancestry)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn nth_child(node: Node, ancestry: &[Node], nth: i64) -> bool {
    if nth == 0 {
        return false;
    }
    let Some(parent) = ancestry.first() else { return false };
    let Some(names) = keys::keys(parent.kind()) else {
        return false;
    };
    names.iter().any(|name| match step(&Got::Node(*parent), name) {
        Got::List(view, items) => {
            let at = if nth < 0 { items.len() as i64 + nth } else { nth - 1 };
            at >= 0
                && items
                    .get(at as usize)
                    .is_some_and(|item| typed(view, *item) == Some(node))
        }
        _ => false,
    })
}

fn attribute(name: &str, op: Option<AttrOp>, value: Option<&AttrValue>, node: Node) -> Answer {
    let path: Vec<&str> = name.split('.').collect();
    let got = get_path(node, &path);
    let (Some(op), Some(value)) = (op, value) else {
        return Ok(!matches!(got, Got::Null | Got::Undefined));
    };
    let wanted = match value {
        AttrValue::Text(text) => Js::Str(text.clone()),
        AttrValue::Number(number) => Js::Num(*number),
        AttrValue::Type(_) | AttrValue::Regex { .. } => Js::Undefined,
    };
    Ok(match (op, value) {
        (AttrOp::Equal, AttrValue::Regex { pattern, flags }) => match &got {
            Got::Str(text) => test(pattern, flags, text)?,
            _ => false,
        },
        (AttrOp::NotEqual, AttrValue::Regex { pattern, flags }) => !test(pattern, flags, &text_of(&got))?,
        (AttrOp::Equal, AttrValue::Type(kind)) => kind_of(&got) == kind,
        (AttrOp::NotEqual, AttrValue::Type(kind)) => kind_of(&got) != kind,
        (AttrOp::Equal, _) => text_of(&got) == literal_text(value),
        (AttrOp::NotEqual, _) => text_of(&got) != literal_text(value),
        (AttrOp::Below, _) => below(&to_js(&got), &wanted),
        (AttrOp::AtMost, _) => at_most(&to_js(&got), &wanted),
        (AttrOp::Above, _) => below(&wanted, &to_js(&got)),
        (AttrOp::AtLeast, _) => at_most(&wanted, &to_js(&got)),
    })
}

fn literal_text(value: &AttrValue) -> String {
    match value {
        AttrValue::Number(number) => text_of(&Got::Num(*number)),
        AttrValue::Text(text) => text.clone(),
        _ => String::new(),
    }
}

thread_local! {
    static COMPILED: std::cell::RefCell<HashMap<(String, String), Rc<Option<JsRegex>>>> = Default::default();
}

fn test(pattern: &str, flags: &str, text: &str) -> Answer {
    let regex = COMPILED.with(|compiled| {
        let key = (pattern.to_string(), flags.to_string());
        compiled
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| Rc::new(JsRegex::new(pattern, flags)))
            .clone()
    });
    let units: Vec<u16> = text.encode_utf16().collect();
    regex
        .as_ref()
        .as_ref()
        .ok_or(Unanswered)?
        .test(&units)
        .ok_or(Unanswered)
}

fn class(name: &str, node: Node) -> bool {
    let kind = node.kind();
    let expression = || {
        kind.ends_with("Expression")
            || kind.ends_with("Literal")
            || (kind == "Identifier" && seen_parent(node).is_none_or(|parent| !parent.is("MetaProperty")))
            || kind == "MetaProperty"
    };
    match name {
        "statement" => kind.ends_with("Statement") || kind.ends_with("Declaration"),
        "declaration" => kind.ends_with("Declaration"),
        "pattern" => kind.ends_with("Pattern") || expression(),
        "expression" => expression(),
        "function" => matches!(
            kind,
            "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
        ),
        _ => false,
    }
}
