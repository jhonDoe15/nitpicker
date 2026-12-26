//! `endsWithBoundary` and `startsWithBoundary`: whether a built string ends or starts at a separator.
use super::names::{cooked, name_text, words_of};
use super::writes::resolve_constant;
use super::writes::write_expressions;
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::changed_uses::is_changed;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const BOUNDARY_CHARACTERS: &str = "/\\.:-_@?#=&";
const SEPARATOR_WORDS: &[&str] = &["sep", "separator", "slash", "delimiter"];
const JOINING_CALLS: &[&str] = &["concat", "join", "resolve"];
const MAX_DEPTH: usize = 6;

static LEADING_BOUNDARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[.@/]").expect("pattern"));

fn ends_with_boundary_character(text: &str) -> bool {
    text.chars()
        .next_back()
        .is_none_or(|last| BOUNDARY_CHARACTERS.contains(last))
}

fn names_separator(node: Node) -> bool {
    name_text(node).is_some_and(|name| {
        words_of(&name)
            .iter()
            .any(|word| SEPARATOR_WORDS.contains(&word.as_str()))
    })
}

struct Step<'v> {
    ends: bool,
    next: Vec<Node<'v>>,
}

fn separator<'v>() -> Step<'v> {
    Step {
        ends: true,
        next: Vec::new(),
    }
}

fn plain<'v>() -> Step<'v> {
    Step {
        ends: false,
        next: Vec::new(),
    }
}

fn template_step(node: Node) -> Step {
    let last = node
        .nodes("quasis")
        .last()
        .and_then(|quasi| cooked(*quasi))
        .unwrap_or_default();
    if !last.is_empty() {
        return Step {
            ends: ends_with_boundary_character(&last),
            next: Vec::new(),
        };
    }
    match node.nodes("expressions").last() {
        None => separator(),
        Some(expression) => Step {
            ends: false,
            next: vec![*expression],
        },
    }
}

fn call_step(node: Node) -> Step {
    let Some(callee) = node.node("callee") else {
        return plain();
    };
    if names_separator(callee) {
        return separator();
    }
    let joining = name_text(callee).is_some_and(|name| JOINING_CALLS.contains(&name.as_str()));
    match node.nodes("arguments").last() {
        Some(last) if joining => Step {
            ends: false,
            next: vec![*last],
        },
        _ => plain(),
    }
}

fn operands_of(node: Node) -> Option<Vec<Node>> {
    let part = |key: &str| node.node(key);
    match node.kind() {
        "BinaryExpression" if node.text("operator").as_deref() == Some("+") => {
            Some(part("right").into_iter().collect())
        }
        "ConditionalExpression" => Some([part("consequent"), part("alternate")].into_iter().flatten().collect()),
        "LogicalExpression" => Some([part("left"), part("right")].into_iter().flatten().collect()),
        _ => None,
    }
}

const ELEMENT_CALLBACKS: &[&str] = &["some", "every", "find", "findIndex", "filter"];

fn built_elements(node: Node) -> Option<Vec<Node>> {
    if node.is("CallExpression") {
        let mapped = node
            .node("callee")
            .filter(|callee| callee.is("MemberExpression") && name_text(*callee).as_deref() == Some("map"));
        let callback = node
            .nodes("arguments")
            .first()
            .copied()
            .filter(|callback| mapped.is_some() && callback.is("ArrowFunctionExpression"))?;
        return callback
            .node("body")
            .filter(|body| !body.is("BlockStatement"))
            .map(|body| vec![body]);
    }
    let elements = node
        .is("ArrayExpression")
        .then(|| node.list("elements"))
        .filter(|elements| !elements.is_empty())?;
    elements
        .into_iter()
        .map(|element| element.filter(|element| !element.is("SpreadElement")))
        .collect()
}

/// What the parameter of a `some` or `filter` callback ranges over, when the file builds the list.
fn iterated_elements<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<Vec<Node<'v>>> {
    let name = defs(scopes, identifier).into_iter().next()?.name;
    let callback = name
        .parent()
        .filter(|callback| callback.is("ArrowFunctionExpression") && callback.nodes("params").first() == Some(&name))?;
    let call = callback.parent().filter(|call| call.is("CallExpression"))?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    name_text(callee).filter(|method| ELEMENT_CALLBACKS.contains(&method.as_str()))?;
    let object = callee.node("object")?;
    if is_changed(scopes, object) {
        None
    } else {
        built_elements(resolve_constant(scopes, object))
    }
}

fn boundary_step<'v>(scopes: &Scopes<'_, 'v>, resolved: Node<'v>) -> Step<'v> {
    if let Some(text) = string_value(Some(resolved)) {
        return Step {
            ends: ends_with_boundary_character(&text),
            next: Vec::new(),
        };
    }
    match resolved.kind() {
        "TemplateLiteral" => return template_step(resolved),
        "CallExpression" => return call_step(resolved),
        _ => {}
    }
    if let Some(next) = operands_of(resolved) {
        return Step { ends: false, next };
    }
    if names_separator(resolved) {
        return separator();
    }
    if resolved.is("Identifier") {
        return match iterated_elements(scopes, resolved) {
            Some(elements) => Step {
                ends: elements.into_iter().all(|element| ends_with_boundary(scopes, element)),
                next: Vec::new(),
            },
            None => Step {
                ends: false,
                next: write_expressions(scopes, resolved),
            },
        };
    }
    plain()
}

/// `endsWithBoundary`.
pub fn ends_with_boundary<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let mut pending = vec![(node, 0usize)];
    let mut index = 0;
    while index < pending.len() {
        let (item, depth) = pending[index];
        index += 1;
        if depth > MAX_DEPTH {
            return true;
        }
        let step = boundary_step(scopes, resolve_constant(scopes, item));
        if step.ends {
            return true;
        }
        pending.extend(step.next.into_iter().map(|next| (next, depth + 1)));
    }
    false
}

/// `startsWithBoundary`.
pub fn starts_with_boundary<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let mut pending = vec![node];
    let mut index = 0;
    while index < pending.len() {
        let resolved = resolve_constant(scopes, pending[index]);
        index += 1;
        if let Some(text) = string_value(Some(resolved)) {
            return text.is_empty() || LEADING_BOUNDARY.is_match(&text);
        }
        if resolved.is("TemplateLiteral") {
            let first = resolved
                .nodes("quasis")
                .first()
                .map(|quasi| cooked(*quasi).unwrap_or_else(|| "null".to_string()));
            return first.is_some_and(|text| LEADING_BOUNDARY.is_match(&text));
        }
        if resolved.is("BinaryExpression") && resolved.text("operator").as_deref() == Some("+") {
            pending.extend(resolved.node("left"));
        }
    }
    false
}
