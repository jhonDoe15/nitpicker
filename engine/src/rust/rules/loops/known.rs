//! What the code around a node has checked before it runs: the conditions it is under, and the earlier statements of
//! its blocks that leave or panic otherwise.
use super::passes::leaving::{goes_on, leaves};
use crate::rust::rules::support::View;

pub const TRUE: &str = "true";
pub const FALSE: &str = "false";
const COMPARED: &[(&str, &str)] = &[
    ("==", "!="),
    ("!=", "=="),
    ("<=", ">"),
    (">=", "<"),
    ("<", ">="),
    (">", "<="),
];

/// A comparison that holds, written without spaces, or a value that is true or false.
pub struct Fact {
    pub left: String,
    pub operator: &'static str,
    pub right: String,
    /// The byte after which nothing may change for the fact to hold.
    pub since: usize,
}

/// The place of the first comparison outside of brackets.
fn comparison(text: &str) -> Option<(usize, &'static str, &'static str)> {
    let mut depth = 0;
    for (at, letter) in text.char_indices() {
        match letter {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ if depth == 0 => {
                if let Some((operator, opposite)) =
                    COMPARED.iter().find(|(operator, _)| text[at..].starts_with(operator))
                {
                    return Some((at, operator, opposite));
                }
            }
            _ => {}
        }
    }
    None
}

fn fact(text: &str, holds: bool, since: usize) -> Fact {
    let text: String = text.split_whitespace().collect();
    if let Some((at, operator, opposite)) = comparison(&text) {
        let right = text[at + operator.len()..].to_string();
        return Fact {
            left: text[..at].to_string(),
            operator: if holds { operator } else { opposite },
            right,
            since,
        };
    }
    Fact {
        left: text,
        operator: if holds { TRUE } else { FALSE },
        right: String::new(),
        since,
    }
}

fn facts_of(view: &View, condition: u32, holds: bool, since: usize, facts: &mut Vec<Fact>) {
    let parts = view.children(condition);
    match view.kind(condition) {
        "parenthesized_expression" if parts.len() == 1 => facts_of(view, parts[0], holds, since, facts),
        "unary_expression" if parts.len() == 1 && view.text(condition).starts_with('!') => {
            facts_of(view, parts[0], !holds, since, facts)
        }
        "binary_expression" if parts.len() == 2 && view.marks(condition) == if holds { "&&" } else { "||" } => {
            for part in parts {
                facts_of(view, *part, holds, since, facts);
            }
        }
        _ => facts.push(fact(view.text(condition), holds, since)),
    }
}

/// The arguments of a macro, split at the commas outside of brackets.
fn macro_arguments(text: &str) -> Vec<&str> {
    let inner = text
        .split_once('(')
        .map(|(_, rest)| rest.strip_suffix(')').unwrap_or(rest))
        .unwrap_or_default();
    let mut depth = 0;
    inner
        .split(|letter: char| {
            match letter {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
            letter == ',' && depth == 0
        })
        .collect()
}

fn asserted(view: &View, called: u32, facts: &mut Vec<Fact>) {
    let since = view.nodes[called as usize].end;
    let given = macro_arguments(view.text(called));
    match (
        view.field(called, "macro").map(|name| view.text(name)),
        given.as_slice(),
    ) {
        (Some("assert" | "ensure"), [condition, ..]) if !condition.contains("||") => {
            facts.extend(condition.split("&&").map(|part| fact(part, true, since)));
        }
        (Some("assert_eq"), [left, right, ..]) => facts.push(fact(&format!("{left}=={right}"), true, since)),
        _ => {}
    }
}

fn never_passes(view: &View, branch: u32) -> bool {
    let last = view.children(branch).last().copied();
    let block = if view.kind(branch) == "else_clause" {
        last
    } else {
        Some(branch)
    };
    let ending = block.and_then(|block| view.children(block).last().copied());
    leaves(view, branch).is_some()
        || ending.is_some_and(|ending| goes_on(view, ending) && view.text(ending).starts_with("continue"))
}

fn facts_after(view: &View, statement: u32, facts: &mut Vec<Fact>) {
    let inner = if view.kind(statement) == "expression_statement" {
        view.children(statement).first().copied()
    } else {
        Some(statement)
    };
    let Some(inner) = inner else { return };
    if view.kind(inner) == "macro_invocation" {
        return asserted(view, inner, facts);
    }
    let Some(condition) = view
        .field(inner, "condition")
        .filter(|_| view.kind(inner) == "if_expression")
    else {
        return;
    };
    let since = view.nodes[inner as usize].end;
    let stops = |branch: &str| {
        view.field(inner, branch)
            .is_some_and(|branch| never_passes(view, branch))
    };
    if stops("consequence") {
        facts_of(view, condition, false, since, facts);
    } else if stops("alternative") {
        facts_of(view, condition, true, since, facts);
    }
}

/// Everything known at a node of a function.
pub fn facts_at(view: &View, node: u32) -> Vec<Fact> {
    let mut facts = Vec::new();
    let mut at = node;
    while let Some(outer) = view.parent(at).filter(|outer| view.kind(*outer) != "function_item") {
        match view.kind(outer) {
            "if_expression" => {
                let condition = view.field(outer, "condition").filter(|condition| *condition != at);
                if let Some(condition) = condition {
                    let since = view.nodes[condition as usize].end;
                    facts_of(
                        view,
                        condition,
                        view.field(outer, "consequence") == Some(at),
                        since,
                        &mut facts,
                    );
                }
            }
            "binary_expression"
                if view.children(outer).last() == Some(&at) && matches!(view.marks(outer), "&&" | "||") =>
            {
                let left = view.children(outer)[0];
                facts_of(
                    view,
                    left,
                    view.marks(outer) == "&&",
                    view.nodes[left as usize].end,
                    &mut facts,
                );
            }
            "block" => {
                for statement in view.children(outer).iter().take_while(|statement| **statement != at) {
                    facts_after(view, *statement, &mut facts);
                }
            }
            _ => {}
        }
        at = outer;
    }
    facts
}
