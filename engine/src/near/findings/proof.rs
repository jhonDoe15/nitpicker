//! The proof that two functions compute the same, with and without their local helpers inlined.
use super::align::{State, align_trees};
use super::describe::{Described, Finding, describe};
use super::logic::{ProofSide, proves_same};
use super::{Prepared, names_unlike_items, oriented, verdict};
use crate::near::tree::Tree;

fn proved_logic(pair: [&Prepared; 2], state: &State, template: &Tree) -> Option<Finding> {
    let [first, second] = pair;
    if names_unlike_items(&first.tree, &second.tree) {
        return None;
    }
    let sides = pair.map(|unit| ProofSide {
        file: &unit.file,
        tree: &unit.tree,
    });
    proves_same(&sides).then(|| {
        describe(&Described {
            verdict: "same",
            pair,
            state,
            template,
            run: None,
            proof: Some("logic"),
        })
    })
}

pub(super) fn inlined_proof(sides: [&Prepared; 2]) -> Option<Finding> {
    let pair = oriented(sides);
    let (state, template) = align_trees(&pair[0].tree, &pair[1].tree);
    if verdict::whole(&pair[0].tree, &pair[1].tree, &state) == Some("same") {
        return Some(describe(&Described {
            verdict: "same",
            pair,
            state: &state,
            template: &template,
            run: None,
            proof: Some("inlined"),
        }));
    }
    proved_logic(pair, &state, &template)
}

fn span(statements: &[&Tree]) -> (i64, i64) {
    let start = statements.iter().filter_map(|node| node.start).min();
    let end = statements.iter().filter_map(|node| node.end).max();
    (start.unwrap_or_default(), end.unwrap_or_default())
}

pub(super) fn proof_of(sides: [&Prepared; 2]) -> Option<Finding> {
    let pair = oriented(sides);
    let [first, second] = pair;
    let (state, template) = align_trees(&first.tree, &second.tree);
    let whole = verdict::whole(&first.tree, &second.tree, &state);
    let described = |verdict| {
        describe(&Described {
            verdict,
            pair,
            state: &state,
            template: &template,
            run: None,
            proof: None,
        })
    };
    if whole == Some("same") {
        return Some(described("same"));
    }
    if let Some(found) = proved_logic(pair, &state, &template) {
        return Some(found);
    }
    if let Some(verdict) = whole {
        return Some(described(verdict));
    }
    let run = verdict::shared_run(&first.tree, &second.tree)?;
    Some(describe(&Described {
        verdict: "partial-run",
        pair,
        state: &run.state,
        template: &run.template,
        run: Some([span(&run.statements[0]), span(&run.statements[1])]),
        proof: None,
    }))
}
