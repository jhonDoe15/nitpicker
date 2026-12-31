//! What a ratchet holds: a head finding no worse than the base one that names the same thing is not new.
use super::flow::{Advice, Context, Entry};
use super::keys::{self, Moves, normalize};
use super::request::{Finding, Ratchet};
use crate::engine::collation::locale_compare;
use crate::project::exceptions::sentence;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

pub struct Held {
    pub new: Vec<Entry>,
    pub held: Vec<Entry>,
    pub matched_base: HashSet<usize>,
}

const BASE_MARKER: &str = "{base}";

fn number(value: f64) -> String {
    format!("{value}")
}

fn advised(mut entry: Entry, message: String, allowed_form: Option<String>) -> Entry {
    entry.message = message.clone();
    entry.advice = Some(Advice { message, allowed_form });
    entry.modified = true;
    entry
}

pub fn worse(context: &Context, entry: Entry, base_value: f64) -> Entry {
    let finding = &context.head[entry.head];
    let Some(ratchet) = &finding.ratchet else { return entry };
    let Some(worse) = &ratchet.worse_message else { return entry };
    let value = number(base_value);
    let message = worse.replace(BASE_MARKER, &value);
    let kept = finding.allowed_form.as_ref().filter(|form| message.contains(form.as_str()));
    let allowed = (ratchet.worse_allowed_form.as_ref())
        .map(|form| form.replace(BASE_MARKER, &value))
        .or_else(|| kept.cloned());
    advised(entry, message, allowed)
}

fn grown(finding: &Finding, ratchet: &Ratchet, entry: Entry, base_value: f64) -> Entry {
    let Some(advice) = &ratchet.growth_advice else { return entry };
    let message = sentence::insert_before(&entry.message, &advice.replace(BASE_MARKER, &number(base_value)));
    let allowed = match &ratchet.growth_allowed_form {
        None => finding.allowed_form.clone(),
        Some(form) => Some(
            (finding.allowed_form.iter().chain([form]))
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" "),
        ),
    };
    advised(entry, message, allowed)
}

fn ratchet_key(finding: &Finding, path: Option<&str>, identity: &str, moves: Option<&Moves>) -> String {
    let mut named = finding.clone();
    named.identity = identity.to_string();
    if let Some(path) = path {
        named.path = path.to_string();
    }
    moves.map_or_else(|| Moves::unmoved_key(&named), |moves| moves.key(&named))
}

pub fn growth_advice(context: &Context, findings: Vec<Entry>) -> Vec<Entry> {
    let values: HashMap<String, f64> = (context.base.iter())
        .filter_map(|base| {
            let ratchet = base.ratchet.as_ref()?;
            Some((ratchet_key(base, None, &ratchet.key, Some(&context.moves)), ratchet.value))
        })
        .collect();
    findings
        .into_iter()
        .map(|entry| {
            let finding = &context.head[entry.head];
            let Some(ratchet) = finding.ratchet.as_ref().filter(|ratchet| ratchet.growth_advice.is_some()) else {
                return entry;
            };
            match values.get(&ratchet_key(finding, None, &ratchet.key, None)) {
                Some(value) => grown(finding, ratchet, entry, *value),
                None => entry,
            }
        })
        .collect()
}

/// Which of a finding's two keys a pass matches on.
#[derive(Clone, Copy)]
enum KeyOf {
    Declaration,
    Key,
}

fn key_of(by: KeyOf, finding: &Finding, path: Option<&str>, moves: Option<&Moves>) -> Option<String> {
    let ratchet = finding.ratchet.as_ref()?;
    let identity = match by {
        KeyOf::Declaration => ratchet.declaration_key.as_ref()?,
        KeyOf::Key => &ratchet.key,
    };
    Some(ratchet_key(finding, path, identity, moves))
}

fn group(base: impl Iterator<Item = (usize, Option<String>)>) -> HashMap<String, Vec<usize>> {
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (at, key) in base {
        if let Some(key) = key {
            groups.entry(key).or_default().push(at);
        }
    }
    groups
}

struct Pass<'c, 'r> {
    context: &'c Context<'r>,
    matched: HashSet<usize>,
    held: Vec<Entry>,
    grew: Vec<Entry>,
}

enum Decision {
    Unmatched(Entry),
    Grew(Entry),
    Held(Entry),
}

impl Pass<'_, '_> {
    /// Takes the base findings in `groups` for the head ones, the largest head first; returns those left.
    fn hold(&mut self, head: Vec<Entry>, groups: &HashMap<String, Vec<usize>>, by: KeyOf) -> Vec<Entry> {
        let mut left: HashMap<usize, f64> = HashMap::new();
        let mut spent: HashSet<usize> = HashSet::new();
        let value = |entry: &Entry| {
            (self.context.head[entry.head].ratchet.as_ref()).map_or(0.0, |ratchet| ratchet.value)
        };
        let mut order: Vec<usize> = (0..head.len()).collect();
        order.sort_by(|a, b| value(&head[*b]).partial_cmp(&value(&head[*a])).unwrap_or(Ordering::Equal));
        let mut slots: Vec<Option<Entry>> = head.into_iter().map(Some).collect();
        let mut decided: Vec<Option<Decision>> = slots.iter().map(|_| None).collect();
        for at in order {
            let mut entry = slots[at].take().expect("each entry is decided once");
            let finding = &self.context.head[entry.head];
            let candidates: Vec<usize> = self
                .candidates(entry.head, groups, by)
                .into_iter()
                .filter(|base| !spent.contains(base))
                .collect();
            let room = |base: usize| {
                let ratchet = self.context.base[base].ratchet.as_ref().expect("grouped by ratchet");
                left.get(&base).copied().unwrap_or(ratchet.value)
            };
            let chosen = (finding.ratchet.as_ref())
                .and_then(|ratchet| Some((ratchet, closest(&candidates, ratchet.value, room)?)));
            decided[at] = Some(match chosen {
                None => Decision::Unmatched(entry),
                Some((ratchet, base)) => {
                    let available = room(base);
                    let was = self.context.base[base].ratchet.as_ref().expect("grouped by ratchet").value;
                    if ratchet.value > available {
                        Decision::Grew(worse(self.context, entry, was))
                    } else {
                        if ratchet.divisible && ratchet.value < available {
                            left.insert(base, available - ratchet.value);
                        } else {
                            spent.insert(base);
                        }
                        self.matched.insert(base);
                        entry.held_at = Some(was);
                        entry.modified = true;
                        Decision::Held(entry)
                    }
                }
            });
        }
        let mut unmatched = Vec::new();
        for decision in decided.into_iter().flatten() {
            match decision {
                Decision::Unmatched(entry) => unmatched.push(entry),
                Decision::Grew(entry) => self.grew.push(entry),
                Decision::Held(entry) => self.held.push(entry),
            }
        }
        unmatched
    }

    fn candidates(&self, head: usize, groups: &HashMap<String, Vec<usize>>, by: KeyOf) -> Vec<usize> {
        let finding = &self.context.head[head];
        if finding.ratchet.is_none() || self.context.held_on_touched_line(head) {
            return Vec::new();
        }
        let moves = Moves::none();
        let Some(found) = key_of(by, finding, None, Some(&moves)).and_then(|key| groups.get(&key)) else {
            return Vec::new();
        };
        (found.iter().copied())
            .filter(|base| {
                self.context.touch.as_ref().is_none_or(|touch| {
                    touch.keeps_base_spans(finding, &self.context.base[*base], &self.context.moves.files)
                })
            })
            .collect()
    }
}

fn closest(candidates: &[usize], value: f64, room: impl Fn(usize) -> f64) -> Option<usize> {
    let holding: Vec<usize> = candidates.iter().copied().filter(|base| room(*base) >= value).collect();
    let smallest = !holding.is_empty();
    let pool: &[usize] = if smallest { &holding } else { candidates };
    let target = (pool.iter().map(|base| room(*base)))
        .reduce(|a, b| if smallest { a.min(b) } else { a.max(b) })?;
    pool.iter().copied().find(|base| room(*base) == target)
}

pub fn hold(context: &Context, new: Vec<Entry>, unmatched_base: &[usize]) -> Held {
    let mut pass = Pass { context, matched: HashSet::new(), held: Vec::new(), grew: Vec::new() };
    let grouped = |matched: &HashSet<usize>, by: KeyOf| {
        group(
            (unmatched_base.iter().filter(|at| !matched.contains(at)))
                .map(|at| (*at, key_of(by, &context.base[*at], None, Some(&context.moves)))),
        )
    };
    let by_declaration = grouped(&pass.matched, KeyOf::Declaration);
    let rest = pass.hold(new, &by_declaration, KeyOf::Declaration);
    let same_path = grouped(&pass.matched, KeyOf::Key);
    let rest = pass.hold(rest, &same_path, KeyOf::Key);
    let folders = folder_moves(&context.moves);
    let moved_folders = group(
        (unmatched_base.iter())
            .filter(|at| {
                let folder = context.base[**at].ratchet.as_ref().is_some_and(|ratchet| ratchet.path_is_folder);
                folder && !pass.matched.contains(at)
            })
            .map(|at| (*at, moved_folder_key(&context.base[*at], &folders))),
    );
    let rest = pass.hold(rest, &moved_folders, KeyOf::Key);
    let mut new = pass.grew;
    new.extend(rest);
    Held { new, held: pass.held, matched_base: pass.matched }
}

type Votes = HashMap<String, Vec<(String, u64)>>;

fn folder_moves(moves: &Moves) -> Votes {
    let mut votes: Votes = HashMap::new();
    for (old, new) in &moves.ordered {
        let (from, to) = (keys::specifiers::dirname(old), keys::specifiers::dirname(new));
        if from == to {
            continue;
        }
        let destinations = votes.entry(from).or_default();
        match destinations.iter_mut().find(|(known, _)| *known == to) {
            Some((_, count)) => *count += 1,
            None => destinations.push((to, 1)),
        }
    }
    votes
}

fn moved_folder_key(finding: &Finding, folders: &Votes) -> Option<String> {
    let destinations = folders.get(normalize(&finding.path).as_ref())?;
    let (destination, moved) = destinations.iter().reduce(|best, candidate| {
        let better = match candidate.1.cmp(&best.1) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => locale_compare(&candidate.0, &best.0) == Ordering::Less,
        };
        if better { candidate } else { best }
    })?;
    let ratchet = finding.ratchet.as_ref()?;
    let files = ratchet.folder_files.unwrap_or(ratchet.value);
    (*moved as f64 * 2.0 > files)
        .then(|| key_of(KeyOf::Key, finding, Some(destination), Some(&Moves::none())))
        .flatten()
}
