//! `no-full-list-for-early-answer` and `no-key-list-lookup`: code in the slower form of a pair of the shared table of
//! equal forms, where every condition of the pair is visibly met. What cannot be seen counts as not met.
mod compiled;
mod conditions;
mod silence;
#[cfg(test)]
mod tests;

use crate::custom::typescript::pattern::Env;
use crate::equal_forms::Place;
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::open_repeat;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::truthiness::options::is_strict_null_checks;
use crate::typescript::rules::typed::types::Types;
use compiled::{Entry, entries_of};
use std::cell::RefCell;

pub const FULL_LIST: &str = "no-full-list-for-early-answer";
pub const KEY_LIST: &str = "no-key-list-lookup";
const LONGEST: usize = 60;
/// Expressions that need no parentheses as an operand or in front of a method.
const STANDS_ALONE: [&str; 6] =
    ["CallExpression", "Identifier", "Literal", "MemberExpression", "TSNonNullExpression", "ThisExpression"];

/// What a condition can look at: the file, its names and the compiler's types.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    pub scopes: &'a Scopes<'a, 'a>,
    pub types: &'a RefCell<Types>,
    pub text: &'a str,
}

impl Facts<'_> {
    pub fn source(&self, node: Node) -> &str {
        self.text.get(node.start() as usize..node.end() as usize).unwrap_or_default()
    }
}

impl<'a> Facts<'a> {
    /// The values the file gives a name, at its declaration and later, or the expression itself when it is no name.
    pub fn values_of(&self, node: Node<'a>) -> Vec<Node<'a>> {
        let Some(symbol) = variable_of(self.scopes, node).filter(|_| node.is("Identifier")) else { return vec![node] };
        let definitions = self.scopes.defs(symbol);
        let started = definitions.iter().filter_map(|definition| {
            definition.node.node("init").filter(|_| definition.node.node("id") == Some(definition.name))
        });
        let references = self.scopes.references(symbol);
        let written = references.iter().filter_map(|reference| {
            let assignment = reference.identifier.parent().filter(|parent| parent.is("AssignmentExpression"))?;
            assignment.node("right").filter(|_| assignment.node("left") == Some(reference.identifier))
        });
        started.chain(written).collect()
    }

    /// The values the file gives any field of this name: in a class, in an object or by an assignment.
    pub fn values_of_field(&self, member: Node<'a>, name: &str) -> Vec<Node<'a>> {
        let is_named = |key: Option<Node>| key.and_then(|key| key.name()).as_deref() == Some(name);
        let given = |node: Node<'a>| match node.kind() {
            "PropertyDefinition" | "Property" => node.node("value").filter(|_| is_named(node.node("key"))),
            "AssignmentExpression" => {
                let left = node.node("left").filter(|left| left.is("MemberExpression"));
                node.node("right").filter(|_| is_named(left.and_then(|left| left.node("property"))))
            }
            _ => None,
        };
        member.view.nodes().filter_map(given).collect()
    }
}

fn shown(source: &str) -> String {
    let line = source.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > LONGEST { line.chars().take(LONGEST - 1).collect::<String>() + "…" } else { line }
}

fn message(facts: Facts, entry: &Entry, node: Node, env: &Env) -> String {
    let named = crate::custom::matcher::metavariables::pattern();
    let filled = named.replace_all(&entry.pair.message, |found: &regex::Captures| {
        let taken = env.iter().find(|(name, _)| *name == &found[1]).and_then(|(_, nodes)| nodes.first());
        let hole = found.get(0).expect("a match");
        let (before, after) = (&entry.pair.message[..hole.start()], &entry.pair.message[hole.end()..]);
        taken.map_or_else(
            || hole.as_str().to_string(),
            |index| {
                let part = node.view.at(*index);
                let text = shown(facts.source(part));
                let is_operand = after.starts_with('.') || before.ends_with("=== ");
                if is_operand && !STANDS_ALONE.contains(&part.kind()) { format!("({text})") } else { text }
            },
        )
    });
    filled.into_owned()
}

fn is_in_place(place: Place, node: Node) -> bool {
    place == Place::Anywhere || open_repeat(node).is_some()
}

fn finding(facts: Facts, rule: &str, node: Node) -> Option<String> {
    entries_of(rule, node).find_map(|entry| {
        let env = entry.matched(facts.scopes, node)?;
        let equal = is_in_place(entry.pair.place, node) && conditions::hold(facts, entry, node, &env);
        equal.then(|| message(facts, entry, node, &env))
    })
}

fn check(context: &mut Context, rule: &'static str) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else { return };
    if !is_strict_null_checks(&types.borrow().session.project.options) {
        return;
    }
    let facts = Facts { scopes, types, text: context.file.text };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression") || node.is("ChainExpression")) {
        if let Some(message) = finding(facts, rule, node) {
            found.push((node.start(), node.end(), message));
        }
        if types.borrow().refused.is_some() {
            return;
        }
    }
    for (start, end, message) in found {
        context.report_range(rule, start, Some(end), message);
    }
}

pub fn no_full_list_for_early_answer(context: &mut Context) {
    check(context, FULL_LIST);
}

pub fn no_key_list_lookup(context: &mut Context) {
    check(context, KEY_LIST);
}
