//! `no-allocating-sort-key` (#6099): `sort_by_key` with a key that is built on the heap, which it builds again for both
//! sides of every comparison. The forms and their conditions are the rows of the shared table of equal forms
//! (`crate::equal_forms`). What cannot be seen counts as not met. No clippy lint covers it.
mod effects;
mod keys;
#[cfg(test)]
mod tests;

use crate::custom::matcher::metavariables;
use crate::custom::rust::pattern::{Compare, Env, Pat, compile};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::equal_forms::{Pair, RUST, read};
use crate::rust::rules::support::{View, in_test, in_test_folder, report};
use keys::Condition;
use std::sync::LazyLock;

/// The rule id, as `rust-rules/<id>` names it.
pub const ID: &str = "no-allocating-sort-key";

static PAIRS: LazyLock<Vec<Pair<Condition>>> = LazyLock::new(|| read(RUST).expect("rust.json is valid"));

thread_local! {
    static SLOWER: Vec<(&'static Pair<Condition>, Pat)> = PAIRS
        .iter()
        .flat_map(|pair| pair.forms.iter().map(move |form| (pair, compile(&form.slow).expect("a Rust pattern"))))
        .collect();
}

/// Reports a sort whose key closure allocates and has no effect.
pub struct AllocatingSortKey;

fn part(env: &Env, hole: &str) -> Option<u32> {
    let (_, taken) = env.iter().find(|(name, _)| *name == hole.trim_start_matches('$'))?;
    taken.nodes.first().copied()
}

fn message(view: &View, pair: &Pair<Condition>, env: &Env) -> String {
    let filled = metavariables::pattern().replace_all(&pair.message, |found: &regex::Captures| {
        let text = part(env, &found[1]).map_or(&found[0], |node| view.text(node));
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    });
    filled.into_owned()
}

fn finding(view: &View, call: u32) -> Option<String> {
    let compare = Compare {
        tree: view,
        text: &view.file.text,
    };
    SLOWER.with(|slower| {
        slower.iter().find_map(|(pair, pattern)| {
            let mut env = Env::new();
            let is_met = |env: &Env| {
                pair.conditions.iter().all(|(hole, conditions)| {
                    part(env, hole).is_some_and(|node| conditions.iter().all(|condition| condition.is_met(view, node)))
                })
            };
            (compare.node(pattern, call, &mut env) && is_met(&env)).then(|| message(view, pair, &env))
        })
    })
}

impl crate::engine::FileRule for AllocatingSortKey {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if in_test_folder(&file.path) || !file.text.contains("by_key") {
            return;
        }
        let view = View::of(file);
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            if let Some(message) = finding(&view, call).filter(|_| !in_test(&view, call)) {
                report(&view, call, ID, message, out);
            }
        }
    }
}
