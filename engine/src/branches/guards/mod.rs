//! Guards in a row that leave the same way, and an `else` that repeats the `else` of the `if` inside the first arm.
pub mod apart;
pub mod condition;
pub mod reading;

use super::names::own_key;
use super::text::line;
use super::{Found, MIN_BLOCK_NODES, short_digest};
use crate::near::text::list_names;
use crate::near::tree::{Tree, is_jump, size_of};
use crate::near::walk::{nodes, only_statement};
use condition::{Operator, if_head, joined, negated};
use reading::{has_no_side_effects, tests_type};
use std::cell::OnceCell;

struct Guard<'t> {
    node: &'t Tree,
    key: OnceCell<String>,
}

impl Guard<'_> {
    fn key(&self) -> &str {
        self.key.get_or_init(|| own_key(self.node.child(1)))
    }

    fn name(&self) -> String {
        let condition = self.node.child(0).text.as_deref().unwrap_or_default();
        format!("`{condition}` (line {})", line(self.node.start))
    }
}

fn is_plain_test(condition: &Tree) -> bool {
    condition.text.is_some() && !tests_type(&[], Some(condition))
}

fn guard_of(node: &Tree) -> Option<Guard<'_>> {
    let has_else = |node: &Tree| node.children.get(2).is_some_and(|otherwise| !otherwise.is("none"));
    if !node.is("if") || has_else(node) {
        return None;
    }
    let body = node.child(1);
    let is_guard = body.is("block") && is_jump(body.children.last()) && is_plain_test(node.child(0));
    is_guard.then(|| Guard {
        node,
        key: OnceCell::new(),
    })
}

/// The guards in a row that leave the same way.
fn guard_runs(statements: &[Tree]) -> Vec<Vec<Guard<'_>>> {
    let mut runs: Vec<Vec<Guard>> = vec![Vec::new()];
    for statement in statements {
        let Some(guard) = guard_of(statement) else {
            runs.push(Vec::new());
            continue;
        };
        let run = runs.last_mut().expect("the first run");
        let extends = run
            .last()
            .is_some_and(|last| has_no_side_effects(guard.node.child(0)) && last.key() == guard.key());
        if extends || run.is_empty() {
            run.push(guard);
        } else {
            runs.push(vec![guard]);
        }
    }
    runs.retain(|run| run.len() > 1);
    runs
}

fn one_guard(file: &str, run: &[Guard]) -> Found {
    let conditions: Vec<&Tree> = run.iter().map(|guard| guard.node.child(0)).collect();
    let names: Vec<String> = run.iter().map(Guard::name).collect();
    let head = if_head(&joined(&conditions, Operator::Or, file), file);
    Found {
        identity: format!("guards:{}", short_digest(run[0].key())),
        line: run[0].node.start,
        subject: format!("The guards {} have the same body", list_names(&names)),
        fix: format!("Merge them into one guard: `{head}`."),
        is_repeat: false,
    }
}

fn else_block(node: &Tree) -> Option<&Tree> {
    node.children
        .get(2)
        .filter(|otherwise| node.is("if") && otherwise.is("block"))
}

fn one_else(file: &str, outer: &Tree) -> Option<Found> {
    let outer_else = else_block(outer)?;
    let inner = only_statement(outer.child(1))?;
    let inner_else = else_block(inner)?;
    let (outer_test, inner_test) = (outer.child(0), inner.child(0));
    if !is_plain_test(outer_test) || !is_plain_test(inner_test) || size_of(outer_else) < MIN_BLOCK_NODES {
        return None;
    }
    let shared = own_key(outer_else);
    let is_mirrored = own_key(inner.child(1)) == shared;
    if (own_key(inner_else) == shared) == is_mirrored {
        return None;
    }
    let merged = if is_mirrored {
        let and = Operator::And.spelled(file);
        format!(
            "{} {and} {}",
            joined(&[outer_test], Operator::And, file),
            negated(inner_test, file)
        )
    } else {
        joined(&[outer_test, inner_test], Operator::And, file)
    };
    Some(Found {
        identity: format!("nested:{}", short_digest(&shared)),
        line: outer.start,
        subject: format!(
            "The `else` on line {} repeats the inner `else` of the `if` on line {}",
            line(outer_else.start),
            line(inner.start)
        ),
        fix: format!(
            "Use one test, `{}`, for the inner branch, and keep a single `else`.",
            if_head(&merged, file)
        ),
        is_repeat: false,
    })
}

pub fn guard_findings(file: &str, tree: &Tree) -> Vec<Found> {
    let nodes = nodes(tree);
    let blocks = nodes.iter().filter(|node| node.is("block"));
    let runs = blocks.flat_map(|block| guard_runs(&block.children));
    let guards = runs.map(|run| one_guard(file, &run));
    let nested = nodes.iter().filter_map(|node| one_else(file, node));
    guards.chain(nested).collect()
}
