//! Functions that share a run of statements, grouped by the run itself.
use super::places::{Form, holes_from_first, joined_form, places_of};
use super::{Group, Links, Match, Side, sorted};
use crate::near::tree::compare_text;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type Place<'u> = (Side<'u>, (i64, i64));

fn run_place<'u>(found: &Match<'u>, side: Side<'u>) -> Place<'u> {
    (side, found.finding.run.expect("a run has lines")[side.side])
}

fn key_of((side, (start, end)): &Place) -> String {
    format!("{} {start}-{end}", side.unit.id)
}

struct Family<'u> {
    form: Form,
    keys: Vec<String>,
    matches: Vec<Rc<Match<'u>>>,
}

fn family_from<'u>(first: &str, links: &Links<'u>) -> Family<'u> {
    let mut family = Family {
        form: Form::default(),
        keys: vec![first.to_owned()],
        matches: Vec::new(),
    };
    let mut known: HashSet<String> = HashSet::from([first.to_owned()]);
    let mut at = 0;
    while at < family.keys.len() {
        let mut linked: Vec<(String, Rc<Match>)> = links
            .of(&family.keys[at])
            .iter()
            .filter(|(other, _)| !known.contains(other))
            .cloned()
            .collect();
        linked.sort_by(|left, right| compare_text(&left.0, &right.0));
        for (other, found) in linked {
            if let Some(form) = joined_form(&family.form, &places_of(&found)) {
                family.form = form;
                known.insert(other.clone());
                family.keys.push(other);
                family.matches.push(found);
            }
        }
        at += 1;
    }
    family
}

fn families_from<'u>(first: &str, links: &mut Links<'u>) -> Vec<Family<'u>> {
    let others = sorted(links.of(first).iter().map(|(other, _)| other.clone()).collect());
    let mut families = Vec::new();
    for other in others {
        if !links.of(first).iter().any(|(linked, _)| *linked == other) {
            continue;
        }
        let family = family_from(first, links);
        let keys: HashSet<String> = family.keys.iter().cloned().collect();
        for key in &keys {
            links.unlink(key, &keys);
        }
        families.push(family);
    }
    families
}

fn group_of<'u>(family: Family<'u>, places: &HashMap<String, Place<'u>>) -> Group<'u> {
    let runs: Vec<Place> = sorted(family.keys).iter().map(|key| places[key]).collect();
    Group {
        units: runs.iter().map(|(side, _)| side.unit.id.clone()).collect(),
        parameters: family
            .matches
            .iter()
            .flat_map(|found| holes_from_first(found))
            .collect(),
        matches: family.matches,
        runs,
    }
}

/// The groups of the same functions, joined into one that lists all their runs.
fn with_all_runs(groups: Vec<Group>) -> Vec<Group> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut joined: Vec<Group> = Vec::new();
    for group in groups {
        match at.get(&group.units.join("|")) {
            Some(known) => {
                joined[*known].matches.extend(group.matches);
                joined[*known].parameters.extend(group.parameters);
                joined[*known].runs.extend(group.runs);
            }
            None => {
                at.insert(group.units.join("|"), joined.len());
                joined.push(group);
            }
        }
    }
    joined
}

pub(super) fn run_groups(matches: Vec<Match>) -> Vec<Group> {
    let mut places: HashMap<String, Place> = HashMap::new();
    let mut links = Links::default();
    for found in matches {
        let found = Rc::new(found);
        let [left, right] = found.pair.map(|side| run_place(&found, side));
        let (one, other) = (key_of(&left), key_of(&right));
        places.insert(one.clone(), left);
        places.insert(other.clone(), right);
        links.set(&one, &other, &found);
        links.set(&other, &one, &found);
    }
    let mut groups = Vec::new();
    for first in sorted(places.keys().cloned().collect()) {
        for family in families_from(&first, &mut links) {
            groups.push(group_of(family, &places));
        }
    }
    with_all_runs(groups)
}
