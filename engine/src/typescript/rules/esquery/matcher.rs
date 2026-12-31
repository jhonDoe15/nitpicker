//! esquery 1.7.0's `generateMatcher`, with the options oxlint passes: its visitor keys, and its own class matcher.
use super::values::{Got, at_most, below, get_path, kind_of, of_value, seen_parent, step, text_of, to_js, typed};
use super::{AttrOp, AttrValue, Op, Sel, Unanswered, children, keys};
use crate::typescript::js_regex::JsRegex;
use crate::typescript::rules::support::static_value::Js;
use crate::typescript::rules::support::view::Node;
use rustc_hash::FxHashMap;

type Answer = Result<bool, Unanswered>;

/// Whether the selector matches the node, which `ancestry` (parent last) leads to.
pub fn matches(sel: &Sel, node: Node, ancestry: &[Node]) -> Answer {
    Ok(match sel {
        Sel::Wildcard => true,
        Sel::Identifier(name) => name.eq_ignore_ascii_case(node.kind()),
        Sel::ExactNode => ancestry.is_empty(),
        Sel::Field(name) => {
            let path: Vec<&str> = name.split('.').collect();
            ancestry
                .iter()
                .nth_back(path.len() - 1)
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
        Sel::Class(name) => class(name, node),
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
        if current.is_nothing() {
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
    let mut ancestry: Vec<Node> = Vec::new();
    let mut pending = vec![(root, 0)];
    while let Some((node, depth)) = pending.pop() {
        ancestry.truncate(depth);
        if any(list, node, &ancestry)? {
            return Ok(true);
        }
        ancestry.push(node);
        pending.extend(children(node).into_iter().rev().map(|child| (child, depth + 1)));
    }
    Ok(false)
}

fn binary(op: Op, left: &(Sel, bool), right: &(Sel, bool), node: Node, ancestry: &[Node]) -> Answer {
    Ok(match op {
        Op::Child => {
            let Some((parent, above)) = ancestry.split_last() else {
                return Ok(false);
            };
            matches(&right.0, node, ancestry)? && matches(&left.0, *parent, above)?
        }
        Op::Descendant => {
            if !matches(&right.0, node, ancestry)? {
                return Ok(false);
            }
            let mut rest = ancestry;
            while let Some((ancestor, above)) = rest.split_last() {
                if matches(&left.0, *ancestor, above)? {
                    return Ok(true);
                }
                rest = above;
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
    let Some(parent) = ancestry.last() else {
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
    let Some(parent) = ancestry.last() else {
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
    let Some(parent) = ancestry.last() else { return false };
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
        return Ok(!got.is_nothing());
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

/// The most answers a pattern keeps, and the longest text it keeps one for: the names of a project repeat.
const KEPT_ANSWERS: usize = 1 << 16;
const KEPT_TEXT: usize = 64;

struct Compiled {
    flags: String,
    regex: Option<JsRegex>,
    known: FxHashMap<String, Option<bool>>,
}

impl Compiled {
    fn test(&mut self, text: &str) -> Option<bool> {
        if let Some(known) = self.known.get(text) {
            return *known;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let answer = self.regex.as_ref()?.test(&units);
        if text.len() <= KEPT_TEXT && self.known.len() < KEPT_ANSWERS {
            self.known.insert(text.to_string(), answer);
        }
        answer
    }
}

thread_local! {
    static COMPILED: std::cell::RefCell<FxHashMap<String, Vec<Compiled>>> = std::cell::RefCell::default();
}

fn test(pattern: &str, flags: &str, text: &str) -> Answer {
    COMPILED.with_borrow_mut(|compiled| {
        if !compiled.contains_key(pattern) {
            compiled.insert(pattern.to_string(), Vec::new());
        }
        let same_pattern = compiled.get_mut(pattern).ok_or(Unanswered)?;
        let at = same_pattern.iter().position(|made| made.flags == flags);
        let at = at.unwrap_or_else(|| {
            same_pattern.push(Compiled {
                flags: flags.to_string(),
                regex: JsRegex::new(pattern, flags),
                known: FxHashMap::default(),
            });
            same_pattern.len() - 1
        });
        same_pattern[at].test(text).ok_or(Unanswered)
    })
}

fn class(name: &str, node: Node) -> bool {
    let kind = node.kind();
    let expression = || {
        kind.ends_with("Expression")
            || kind.ends_with("Literal")
            || (kind == "Identifier" && seen_parent(node).is_none_or(|parent| !parent.is("MetaProperty")))
            || kind == "MetaProperty"
    };
    match name.to_lowercase().as_str() {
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
