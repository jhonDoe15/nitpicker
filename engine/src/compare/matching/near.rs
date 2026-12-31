//! Near duplicates that name copies the base already reported, under another grouping.
use super::Pair;
use crate::compare::flow::{Context, Entry};
use crate::compare::keys::{Map, normalize};
use crate::compare::request::Finding;
use std::collections::{HashMap, HashSet};

struct Unit {
    path: String,
    key: String,
}

struct Copies {
    /// Where the finding is in the list it came from.
    at: usize,
    units: Vec<Unit>,
    is_run: bool,
}

/// The units a near-duplicate identity lists, separated where a `|` starts the next `path#`.
fn split_units(text: &str) -> Vec<&str> {
    let mut units = Vec::new();
    let mut from = 0;
    for (at, _) in text.match_indices('|') {
        let rest = &text[at + 1..];
        if rest.find(['|', '#']).is_some_and(|end| end > 0 && rest[end..].starts_with('#')) {
            units.push(&text[from..at]);
            from = at + 1;
        }
    }
    units.push(&text[from..]);
    units
}

fn copies_of(at: usize, finding: &Finding, renames: &Map) -> Option<Copies> {
    if finding.rule != "near-duplicate" {
        return None;
    }
    let (rest, is_run) = (finding.identity.strip_prefix("near-duplicate-run:"))
        .map(|rest| (rest, true))
        .or_else(|| Some((finding.identity.strip_prefix("near-duplicate:")?, false)))?;
    let units = split_units(rest)
        .into_iter()
        .map(|unit| {
            let (file, place) = match unit.find('#') {
                Some(at) => unit.split_at(at),
                None => unit.split_at(unit.char_indices().next_back().map_or(0, |(at, _)| at)),
            };
            let old = normalize(file);
            let path = renames.get(old.as_ref()).map_or(old.as_ref(), String::as_str).to_string();
            let key = serde_json::to_string(&[
                finding.tool.as_str(),
                &finding.classification,
                &path,
                place,
            ])
            .expect("json");
            Unit { path, key }
        })
        .collect();
    Some(Copies { at, units, is_run })
}

/// For each unit, the copies that name it, in the order they were listed.
fn by_unit<'c>(all: &[&'c Copies]) -> HashMap<&'c str, Vec<usize>> {
    let mut units: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, copies) in all.iter().enumerate() {
        for unit in &copies.units {
            let known = units.entry(&unit.key).or_default();
            if known.last() != Some(&index) {
                known.push(index);
            }
        }
    }
    units
}

fn reported_before(copies: &Copies, base: &[&Copies], units: &HashMap<&str, Vec<usize>>) -> Option<usize> {
    let named_with_all = |unit: &&Unit| {
        let partners: HashSet<&str> = (units.get(unit.key.as_str()).into_iter().flatten())
            .flat_map(|&index| base[index].units.iter().map(|unit| unit.key.as_str()))
            .collect();
        copies.units.iter().all(|unit| partners.contains(unit.key.as_str()))
    };
    let known: Vec<&Unit> = copies.units.iter().filter(named_with_all).collect();
    let is_known = if copies.is_run { known.len() == copies.units.len() } else { !known.is_empty() };
    is_known.then(|| units[known[0].key.as_str()][0])
}

pub fn matches(context: &Context, unmatched: &[usize], head: Vec<Entry>) -> Vec<Pair> {
    let renames = &context.moves.files;
    let copies = |at: &usize| copies_of(*at, &context.base[*at], renames);
    let left: Vec<Copies> = unmatched.iter().filter_map(copies).collect();
    let every: Vec<Copies> = (0..context.base.len()).filter_map(|at| copies(&at)).collect();
    let base: Vec<&Copies> = left.iter().chain(&every).collect();
    let none = Map::new();
    let named: Vec<Copies> = (head.iter().enumerate())
        .filter_map(|(at, entry)| copies_of(at, &context.head[entry.head], &none))
        .collect();
    let units = by_unit(&base);
    let mut pairs = Vec::new();
    let (mut paired_head, mut paired_base) = (HashSet::new(), HashSet::new());
    for copies in &named {
        if let Some(before) = reported_before(copies, &base, &units) {
            paired_head.insert(copies.at);
            paired_base.insert(base[before].at);
            pairs.push(Pair { head: head[copies.at].clone(), base: base[before].at });
        }
    }
    let Some(touch) = &context.touch else { return pairs };
    let free: Vec<&Copies> = left.iter().filter(|copies| !paired_base.contains(&copies.at)).collect();
    let mut units = by_unit(&free);
    for copies in &named {
        if paired_head.contains(&copies.at)
            || copies.units.iter().any(|unit| touch.files.contains_key(unit.path.as_str()))
        {
            continue;
        }
        let Some(before) =
            copies.units.iter().find_map(|unit| units.get(unit.key.as_str())?.first().copied())
        else {
            continue;
        };
        pairs.push(Pair { head: head[copies.at].clone(), base: free[before].at });
        for unit in &free[before].units {
            if let Some(known) = units.get_mut(unit.key.as_str()) {
                known.retain(|&index| index != before);
            }
        }
    }
    pairs
}
