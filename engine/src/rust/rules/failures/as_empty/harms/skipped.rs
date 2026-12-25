use super::Judge;
use crate::rust::rules::failures::as_empty::calls::fate::{Fate, fate};
use crate::rust::rules::failures::as_empty::calls::kinds::is_outdated;
use crate::rust::rules::failures::as_empty::calls::{Called, Relation};
use crate::rust::rules::failures::as_empty::facts::{Harm, Wrong};
use crate::rust::rules::failures::as_empty::walk::state::{Event, Ran};
use crate::rust::rules::support::{bound, reads};
use crate::wording::things::things;
use crate::wording::verbs::Act;
use crate::wording::{has_word, words};

const LIGHT: &[&str] = &["invalidate", "expire", "detach", "block"];
const PASSING: &[&str] = &[
    "tmp",
    "temp",
    "temporary",
    "lock",
    "timer",
    "reaction",
    "typing",
    "progress",
    "spinner",
];
const DONE: &[&str] = &["sent", "done", "completed", "finished", "processed"];
const STATES: &[&str] = &[
    "sent",
    "done",
    "complete",
    "completed",
    "finished",
    "processed",
    "deleted",
    "removed",
    "revoked",
    "canceled",
    "cancelled",
    "archived",
    "success",
];
const SENDS: &[&str] = &["send", "notify", "post", "publish"];
const WHOLE: &[&str] = &["all", "many", "by", "every", "where", "rest", "remaining", "for", "of"];

fn sets_done(sql: &str) -> bool {
    let sql = sql.to_ascii_lowercase();
    let Some((_, set)) = sql.split_once(" set ") else {
        return false;
    };
    let set = set.split(" where ").next().unwrap_or(set);
    set.split(',').any(|part| {
        let Some((name, value)) = part.split_once('=') else {
            return false;
        };
        let (name, value) = (name.trim(), value.trim());
        let state = value.trim_matches(|letter: char| !letter.is_alphanumeric());
        let is_state = ["status", "state"].contains(&name) && STATES.contains(&state);
        let is_flag = DONE.contains(&name) && (value.starts_with("true") || value == "1");
        let is_time = name.strip_suffix("_at").is_some_and(|flag| DONE.contains(&flag)) && !value.starts_with("null");
        is_state || is_flag || is_time
    })
}

fn marks_done(called: &Called) -> bool {
    match (called.act, &called.sql) {
        (Some(Act::Finish), _) => {
            let says_what = !things(&called.name).is_empty() || called.thing.is_some();
            called.first_word() == "mark" || !called.given.is_empty() && says_what
        }
        (Some(Act::Patch), Some(sql)) => sets_done(sql),
        _ => false,
    }
}

impl Judge<'_, '_> {
    fn is_a_clean_up(&self) -> bool {
        is_outdated(&self.read.name)
            || is_outdated(self.function_name())
            || self.read.sql.as_deref().is_some_and(is_outdated)
            || self.names().iter().any(|name| is_outdated(name))
    }

    fn relies(&self, ran: &Ran, skipped: &Called) -> bool {
        let called = &ran.called;
        if ran.fate != Fate::Passed {
            return false;
        }
        let is_sent = SENDS.contains(&called.first_word().as_str()) && !called.is_query();
        let is_light = LIGHT.contains(&called.first_word().as_str());
        let is_passing = has_word(&called.name, PASSING) || has_word(&called.on, PASSING);
        match called.act {
            Some(Act::Remove) => !ran.repeats && !is_light && !is_passing || ran.repeats && !self.is_same(called),
            Some(Act::Make) => !is_sent && (self.is_same(called) || skipped.relation(called) == Relation::Same),
            _ => marks_done(called),
        }
    }

    fn is_the_other_branch(&self, ran: &Ran, skipped: &Called) -> bool {
        ran.because.is_some_and(|because| {
            let inside = self.view.below(because);
            let shares = |word: &String| word.len() > 3 && words(&ran.called.name)[1..].contains(word);
            inside.contains(&skipped.call)
                && inside.contains(&ran.called.call)
                && words(&skipped.name).iter().skip(1).any(shares)
        })
    }

    fn is_made_up_for(&self, path: &[Event], at: usize, skipped: &Called) -> bool {
        path[at..].iter().any(|event| match event {
            Event::Ran(ran) => {
                let called = &ran.called;
                let by_condition = words(&called.name).iter().any(|word| WHOLE.contains(&word.as_str()));
                called.act == Some(Act::Remove)
                    && called.relation(skipped) == Relation::Same
                    && (called.is_query() || by_condition)
                    || called.act == Some(Act::Remove) && self.is_the_other_branch(ran, skipped)
            }
            Event::Read(read) => read.relation(skipped) == Relation::Same && read.name == self.read.name,
            _ => false,
        })
    }

    fn after(&self, construct: u32) -> Vec<u32> {
        let view = self.view;
        let end = view.nodes[construct as usize].end;
        let mut found = Vec::new();
        let mut at = construct;
        while let Some(outer) = view.parent(at).filter(|_| view.kind(at) != "function_item") {
            if view.kind(outer) == "block" {
                let later = view
                    .children(outer)
                    .iter()
                    .filter(|child| view.nodes[**child as usize].start >= end);
                found.extend(later.copied());
            }
            at = outer;
        }
        found
    }

    fn is_about(&self, node: u32, names: &[String]) -> bool {
        let view = self.view;
        let mut known: Vec<String> = names.to_vec();
        let outer: Vec<u32> = std::iter::successors(Some(node), |at| view.parent(*at)).collect();
        for holder in outer.iter().rev().filter(|at| view.kind(**at) == "for_expression") {
            let walked = view.field(*holder, "value");
            if walked.is_some_and(|walked| known.iter().any(|name| reads(view, walked, name))) {
                known.extend(
                    view.field(*holder, "pattern")
                        .map(|one| bound(view, one))
                        .unwrap_or_default(),
                );
            }
        }
        known.iter().any(|name| reads(view, node, name))
    }

    fn left_out(&self, construct: u32) -> Option<Wrong> {
        let names = self.names();
        let later = self
            .after(construct)
            .into_iter()
            .flat_map(|statement| self.calls.inside(statement));
        let mut removals = later.filter(|(node, called)| {
            called.act == Some(Act::Remove)
                && called.changes_a_store()
                && !is_outdated(&called.name)
                && fate(self.view, *node) == Fate::Passed
                && self.is_about(*node, &names)
        });
        removals
            .next()
            .map(|(node, called)| self.wrong(&called, node, Harm::Skipped { relied: 0 }))
    }

    pub fn skipped(&self, path: &[Event]) -> Option<Wrong> {
        if self.outcome.is_endless || self.is_a_clean_up() {
            return None;
        }
        for (at, event) in path.iter().enumerate() {
            let skipped = match event {
                Event::Skipped { called, .. } => called,
                Event::Claimed {
                    node,
                    because: Some(because),
                } if self.claims(*node) => {
                    let Some(wrong) = self.left_out(*because) else { continue };
                    return Some(Wrong {
                        harm: Harm::Skipped {
                            relied: self.line(*node),
                        },
                        ..wrong
                    });
                }
                _ => continue,
            };
            if is_outdated(&skipped.name) || self.is_made_up_for(path, at, skipped) {
                continue;
            }
            let relied = path[at + 1..].iter().find_map(|later| match later {
                Event::Ran(ran) if self.relies(ran, skipped) => Some(ran.called.call),
                Event::Claimed { node, .. } if self.claims(*node) => Some(*node),
                _ => None,
            });
            if let Some(relied) = relied {
                return Some(self.wrong(
                    skipped,
                    skipped.call,
                    Harm::Skipped {
                        relied: self.line(relied),
                    },
                ));
            }
        }
        None
    }
}
