//! no-dupe-characters-character-class: a class element another element, or the others together, already hold, and
//! ranges that overlap.
use super::cover;
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::analysis::chars::print::source;
use crate::typescript::rules::regexp::analysis::chars::unicode_set::UnicodeSet;
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::run::Run;
use std::rc::Rc;

const RULE: &str = "regexp/no-dupe-characters-character-class";

/// The class's elements in `groupElements` groups, the first of each key kept, later ones duplicates of it.
#[derive(Default)]
struct Groups {
    duplicates: Vec<(Id, Id)>,
    characters: Vec<Id>,
    ranges: Vec<Id>,
    others: Vec<Id>,
}

#[derive(PartialEq)]
enum Key {
    Character(u32),
    Range(Vec<(u32, u32)>),
    Raw(String),
}

fn groups(run: &mut Run, class: Id) -> Groups {
    let mut groups = Groups::default();
    let mut keys: Vec<(Key, Id)> = Vec::new();
    for element in run.pattern.children(class).to_vec() {
        let key = match run.pattern.node(element).kind {
            Kind::Character => Key::Character(run.analysis.chars(element).ranges.first().map_or(0, |range| range.0)),
            Kind::CharacterClassRange => Key::Range(run.analysis.chars(element).ranges),
            _ => Key::Raw(run.raw(element)),
        };
        if let Some((_, first)) = keys.iter().find(|(known, _)| *known == key) {
            groups.duplicates.push((*first, element));
            continue;
        }
        match key {
            Key::Character(_) => groups.characters.push(element),
            Key::Range(_) => groups.ranges.push(element),
            Key::Raw(_) => groups.others.push(element),
        }
        keys.push((key, element));
    }
    groups
}

/// `mentionChar`: a character or range with its code points.
fn mention_char(run: &mut Run, id: Id) -> String {
    let node = run.pattern.node(id).clone();
    let code = |value: u32| format!("U+{value:04x}");
    let quoted = run.mention(id);
    match node.kind {
        Kind::Character => format!("{quoted} ({})", code(node.value)),
        Kind::CharacterClassRange => {
            let (low, high) = (run.pattern.node(node.children[0]).value, run.pattern.node(node.children[1]).value);
            format!("{quoted} ({} - {})", code(low), code(high))
        }
        _ => quoted,
    }
}

pub fn check(run: &mut Run) {
    if !run.wants(RULE) {
        return;
    }
    for class in 0..run.pattern.nodes.len() {
        if run.pattern.node(class).kind == Kind::CharacterClass {
            verify(run, class);
        }
    }
}

fn verify(run: &mut Run, class: Id) {
    let groups = groups(run, class);
    let others: Vec<Id> = groups.ranges.iter().chain(&groups.others).copied().collect();
    let set = |run: &Run, id: Id| -> Rc<UnicodeSet> { run.analysis.set(id) };
    let mut subsets: Vec<Id> = Vec::new();
    for (element, duplicate) in &groups.duplicates {
        let message = if run.raw(*duplicate) == run.raw(*element) {
            format!("Unexpected duplicate {}.", mention_char(run, *duplicate))
        } else {
            format!(
                "Unexpected duplicate. {} is a duplicate of {}.",
                mention_char(run, *duplicate),
                mention_char(run, *element)
            )
        };
        run.report_node(RULE, *duplicate, message);
        subsets.push(*duplicate);
    }
    let other_sets: Vec<Rc<UnicodeSet>> = others.iter().map(|other| set(run, *other)).collect();
    let held = CharSet::union_of(run.analysis.env.max, other_sets.iter().map(|other| &other.chars));
    for character in &groups.characters {
        let value = run.pattern.node(*character).value;
        if !held.has(value) {
            continue;
        }
        if let Some(other) = others.iter().find(|other| set(run, **other).chars.has(value)) {
            subset(run, *character, *other);
            subsets.push(*character);
        }
    }
    for element in &others {
        let holder = others.iter().find(|other| {
            *other != element && !subsets.contains(other) && set(run, *element).is_subset_of(&set(run, **other))
        });
        if let Some(holder) = holder {
            subset(run, *element, *holder);
            subsets.push(*element);
        }
    }
    let characters: Vec<Id> = groups.characters.iter().filter(|at| !subsets.contains(at)).copied().collect();
    let total = run.analysis.set_of(&characters);
    let mut cover = cover::Cover::new(run, &others, &subsets, &total);
    for element in &others {
        if subsets.contains(element) {
            continue;
        }
        let mine = set(run, *element);
        if cover.holds(&mine) {
            let holders: Vec<Id> = run
                .pattern
                .children(class)
                .iter()
                .filter(|at| !subsets.contains(at) && *at != element && !set(run, **at).is_disjoint_with(&mine))
                .copied()
                .collect();
            let raws: String = holders.iter().map(|at| run.raw(*at)).collect();
            let mentioned: Vec<String> = holders.iter().map(|at| mention_char(run, *at)).collect();
            let message = format!(
                "{} is already included by the elements '{raws}' ({}).",
                mention_char(run, *element),
                mentioned.join(", ")
            );
            run.report_node(RULE, *element, message);
            subsets.push(*element);
            cover = cover::Cover::new(run, &others, &subsets, &total);
        }
    }
    for (index, range) in groups.ranges.iter().enumerate() {
        if subsets.contains(range) {
            continue;
        }
        for other in others.iter().skip(index + 1) {
            if other == range || subsets.contains(other) {
                continue;
            }
            let intersection = set(run, *range).intersect(&set(run, *other));
            if intersection.is_empty() {
                continue;
            }
            let node = run.pattern.node(*range);
            let (low, high) = (run.pattern.node(node.children[0]).value, run.pattern.node(node.children[1]).value);
            let touching = intersection
                .chars
                .ranges
                .iter()
                .filter(|(from, to)| (*from..=*to).contains(&low) || (*from..=*to).contains(&high))
                .copied();
            let interest = run.analysis.created(touching.collect());
            if !interest.is_empty() {
                let overlap = source(&interest, run.flags);
                let message = format!(
                    "Unexpected overlap of {} and {} was found '{overlap}'.",
                    mention_char(run, *range),
                    mention_char(run, *other)
                );
                run.report_node(RULE, *range, message);
                break;
            }
        }
    }
}

fn subset(run: &mut Run, element: Id, holder: Id) {
    let message = format!("{} is already included in {}.", mention_char(run, element), mention_char(run, holder));
    run.report_node(RULE, element, message);
}
