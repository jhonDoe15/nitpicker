//! Rules about lists that grow with the input and are held whole: turned into one string, or copied only to be
//! walked once. Shared here: `unbounded-lists.mts` of the ESLint plugin.
pub mod json_text;
pub mod single_pass;

use crate::typescript::rules::patterns::syntax::unwrapped;
use crate::typescript::rules::security_values::{resolve_constant, variable_of};
use crate::typescript::rules::support::scope::{DefKind, Reference, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const LIST_WORDS: &[&str] = &["findings", "results", "files", "rows", "entries", "items", "records", "issues", "diagnostics", "violations", "lines", "paths"];
const PASS_STEPS: &[&str] = &["map", "filter", "flatMap", "flat", "sort", "toSorted", "toReversed", "reverse", "concat"];
const LOOPS: &[&str] = &["ForStatement", "ForOfStatement", "ForInStatement", "WhileStatement", "DoWhileStatement"];
const FIXED_VALUES: &[&str] = &["ObjectExpression", "Literal", "TemplateLiteral"];
const MAX_DEPTH: usize = 6;

static LAST_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[a-z0-9_])([A-Za-z][a-z]*)$").expect("pattern"));

/// `isListWord`: whether the last word of a name names a list.
pub fn is_list_word(name: Option<&str>) -> bool {
    let last = LAST_WORD.captures(name.unwrap_or_default()).and_then(|found| found.get(1)).map_or("", |word| word.as_str());
    LIST_WORDS.contains(&last.to_lowercase().as_str())
}

/// `isLoop`.
pub fn is_loop(node: Node) -> bool {
    LOOPS.contains(&node.kind())
}

/// `nameOf`.
pub fn name_of(node: Option<Node>) -> Option<String> {
    node.and_then(|node| node.name()).map(|name| name.into_owned())
}

/// `referencesOf`: `variable.references`, the default value of a parameter as a write.
pub fn references_of<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Vec<Reference<'s>> {
    let Some(symbol) = variable_of(scopes, identifier) else { return Vec::new() };
    let mut found = scopes.references(symbol);
    for definition in scopes.defs(symbol).into_iter().filter(|definition| definition.kind == DefKind::Parameter) {
        let defaulted = definition.name.parent().filter(|pattern| pattern.is("AssignmentPattern") && pattern.node("left") == Some(definition.name));
        if defaulted.is_some() && !found.iter().any(|reference| reference.identifier == definition.name) {
            found.push(Reference { identifier: definition.name, read: false, write: true, as_type: false });
        }
    }
    found.sort_by_key(|reference| reference.identifier.start());
    found
}

fn array_declarator<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<(Node<'s>, Node<'s>)> {
    let definitions = scopes.defs(variable_of(scopes, node)?);
    let [definition] = definitions.as_slice() else { return None };
    let declarator = definition.node.is("VariableDeclarator").then_some(definition.node)?;
    let init = declarator.node("init").filter(|init| init.is("ArrayExpression"))?;
    Some((declarator, init))
}

fn filled_in_loop<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>, declarator: Node<'s>) -> bool {
    references_of(scopes, node).iter().any(|reference| {
        let Some(member) = reference.identifier.parent().filter(|member| member.is("MemberExpression")) else { return false };
        let pushes = name_of(member.node("property")).as_deref() == Some("push") && member.parent().is_some_and(|call| call.is("CallExpression"));
        pushes && member.ancestors().any(|ancestor| is_loop(ancestor) && !ancestor.contains(declarator))
    })
}

fn identifier_expansion<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> (bool, Vec<Node<'s>>) {
    if let Some((declarator, init)) = array_declarator(scopes, node) {
        return (filled_in_loop(scopes, node, declarator), vec![init]);
    }
    let value = resolve_constant(scopes, Some(node)).unwrap_or(node);
    if FIXED_VALUES.contains(&value.kind()) {
        return (false, vec![value]);
    }
    (is_list_word(node.name().as_deref()), Vec::new())
}

fn expansion_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> (bool, Vec<Node<'s>>) {
    match node.kind() {
        "Identifier" => identifier_expansion(scopes, node),
        "MemberExpression" => (!node.flag("computed") && is_list_word(name_of(node.node("property")).as_deref()), Vec::new()),
        "CallExpression" => {
            let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"));
            let step = callee.filter(|callee| PASS_STEPS.contains(&name_of(callee.node("property")).unwrap_or_default().as_str()));
            (false, step.and_then(|callee| callee.node("object")).into_iter().collect())
        }
        "ArrayExpression" => {
            let spreads = node.nodes("elements").into_iter().filter(|element| element.is("SpreadElement")).filter_map(|element| element.node("argument"));
            (false, spreads.collect())
        }
        "ObjectExpression" => {
            let values = node.nodes("properties").into_iter().filter(|property| !property.is("SpreadElement")).filter_map(|property| property.node("value"));
            (false, values.collect())
        }
        _ => (false, Vec::new()),
    }
}

/// `isUnboundedList`: whether a value is, or is built from, a list that grows with the input.
pub fn is_unbounded_list<'s>(scopes: &Scopes<'_, 's>, start: Node<'s>) -> bool {
    let mut pending = vec![(start, 0)];
    let mut expanded = HashSet::new();
    let mut index = 0;
    while index < pending.len() {
        let (node, depth) = pending[index];
        index += 1;
        if depth > MAX_DEPTH || !expanded.insert((node.start(), node.end(), node.kind())) {
            continue;
        }
        let (unbounded, next) = expansion_of(scopes, unwrapped(node));
        if unbounded {
            return true;
        }
        pending.extend(next.into_iter().map(|child| (child, depth + 1)));
    }
    false
}
