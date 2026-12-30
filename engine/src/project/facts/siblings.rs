//! `sibling-copy-edit`: a change to one of two functions that were almost the same, and not to the other.
use super::copies::{Copy, Grouping, groups};
use super::similarity::Similarity;
use super::{Context, Definition, Said, Source, finding, listed};
use crate::project::by_code_units;
use crate::project::rows::Row;
use std::cell::OnceCell;
use std::collections::HashMap;

const RULE: &str = "sibling-copy-edit";
const FIX: &str = "Edit it there too, or merge the copies.";
const MINIMUM_TOKENS: usize = 20;
const MINIMUM_SIMILARITY: f64 = 0.8;

/// A file as the baseline has it.
#[derive(Default)]
pub struct Before {
    pub is_unchanged: bool,
    pub definitions: Vec<Definition>,
}

enum State<'b> {
    Untouched,
    New,
    Edited(&'b Definition),
}

fn is_comparable(definition: &Definition) -> bool {
    matches!(&*definition.kind, "function" | "class") && definition.tokens.len() >= MINIMUM_TOKENS && !definition.entry
}

fn compared(definition: &Definition) -> &[String] {
    definition.untyped_tokens.as_ref().unwrap_or(&definition.tokens)
}

/// What kind of declaration a text starts with.
fn tag(text: &str) -> &str {
    text.split_once('|').map_or(text, |(tag, _)| tag)
}

fn is_same_untyped(before: &Definition, now: &Definition) -> bool {
    before.untyped_tokens.is_some()
        && before.untyped_tokens == now.untyped_tokens
        && tag(&before.code()) == tag(&now.code())
}

fn state<'b>(now: &Definition, before: &'b Before) -> State<'b> {
    if before.is_unchanged {
        return State::Untouched;
    }
    let is_it =
        |other: &&Definition| other.kind == now.kind && other.name == now.name && other.qualifier == now.qualifier;
    match before.definitions.iter().find(is_it) {
        None => State::New,
        Some(before) if before.code() == now.code() || is_same_untyped(before, now) => State::Untouched,
        Some(before) => State::Edited(before),
    }
}

/// Whether the edit took a definition away from another one it is still like.
fn diverges<'t>(similarity: &mut Similarity<'t>, [before, now, other]: [&'t Definition; 3]) -> bool {
    let after = similarity.of(compared(now), compared(other), MINIMUM_SIMILARITY);
    after > 0.0 && similarity.of(compared(before), compared(other), MINIMUM_SIMILARITY) > after
}

fn row(copy: &Copy, mut others: Vec<&str>) -> Row {
    others.sort_by(|left, right| by_code_units(left, right));
    let label = copy.definition.label();
    let said = Said {
        rule: RULE,
        identity: format!("sibling-copy:{label}"),
        text: format!(
            "{label} is edited here but not in {}, where it has almost the same code.",
            listed(&others)
        ),
        form: FIX,
    };
    finding(copy.path, said)
        .symbol(&copy.definition.name)
        .line(copy.definition.line)
}

/// `read` gives a file as the baseline has it. It is asked once for each file with a function that has a copy.
pub fn edited_siblings<'s>(sources: &'s [Source], context: &Context, read: impl Fn(&str) -> Before) -> Vec<Row> {
    let grouping = Grouping {
        rule: RULE,
        across_packages: context.siblings_across_packages,
        is_comparable,
        key: |definition: &'s Definition| (&*definition.kind, &*definition.name),
    };
    let baseline: HashMap<&str, OnceCell<Before>> =
        sources.iter().map(|source| (&*source.path, OnceCell::new())).collect();
    let mut similarity = Similarity::new();
    let mut rows = Vec::new();
    for copies in groups(sources, context, &grouping) {
        let states: Vec<(Copy, State)> = (copies.into_iter())
            .map(|copy| {
                let before = baseline[copy.path].get_or_init(|| read(copy.path));
                (copy, state(copy.definition, before))
            })
            .collect();
        for (copy, state) in &states {
            let State::Edited(before) = state else {
                continue;
            };
            let untouched = states.iter().filter(|(_, state)| matches!(state, State::Untouched));
            let others: Vec<&str> = untouched
                .filter(|(other, _)| diverges(&mut similarity, [*before, copy.definition, other.definition]))
                .map(|(other, _)| other.path)
                .collect();
            if !others.is_empty() {
                rows.push(row(copy, others));
            }
        }
    }
    rows
}
