//! `repeated-key-table`: a table that lacks one or two of the keys that the tables of four or more other modules have.
use super::key_tables::{KeyTable, key_tables};
use super::{Found, listed_up_to};
use crate::project::by_code_units;
use crate::project::facts::Source;
use rustc_hash::{FxHashMap, FxHashSet};

const MIN_KEYS: usize = 3;
const MIN_OTHER_MODULES: usize = 4;
const MAX_MISSING: usize = 2;

/// Keys that a table spells out, sorted, and the modules with such a table.
struct KeySet<'t> {
    keys: Vec<&'t str>,
    paths: Vec<&'t str>,
}

struct Gap<'t> {
    missing: Vec<&'t str>,
    others: Vec<&'t str>,
}

fn full_sets<'t>(tables: &'t [KeyTable]) -> Vec<KeySet<'t>> {
    let mut places: FxHashMap<Vec<&str>, usize> = FxHashMap::default();
    let mut sets: Vec<KeySet> = Vec::new();
    for table in tables {
        let mut keys: Vec<&str> = table.keys.iter().map(String::as_str).collect();
        keys.sort_by(|left, right| by_code_units(left, right));
        let place = *places.entry(keys).or_insert_with_key(|keys| {
            sets.push(KeySet {
                keys: keys.clone(),
                paths: Vec::new(),
            });
            sets.len() - 1
        });
        if !sets[place].paths.contains(&table.path) {
            sets[place].paths.push(table.path);
        }
    }
    sets.retain(|set| set.paths.len() >= MIN_OTHER_MODULES);
    sets
}

/// What `table` lacks of the set, when it has nothing else.
fn gap_of<'t>(table: &KeyTable, own: &FxHashSet<&str>, set: &KeySet<'t>) -> Option<Gap<'t>> {
    if !(own.len() + 1..=own.len() + MAX_MISSING).contains(&set.keys.len()) {
        return None;
    }
    let missing: Vec<&str> = set.keys.iter().copied().filter(|key| !own.contains(key)).collect();
    let mut others: Vec<&str> = set.paths.iter().copied().filter(|path| *path != table.path).collect();
    if missing.len() != set.keys.len() - own.len() || others.len() < MIN_OTHER_MODULES {
        return None;
    }
    others.sort_by(|left, right| by_code_units(left, right));
    Some(Gap { missing, others })
}

/// The set that most other modules have, and of those the one with the fewest missing keys.
fn closest_gap<'t>(table: &KeyTable, sets: &[KeySet<'t>]) -> Option<Gap<'t>> {
    let own: FxHashSet<&str> = table.keys.iter().map(String::as_str).collect();
    let mut closest: Option<Gap> = None;
    for gap in sets.iter().filter_map(|set| gap_of(table, &own, set)) {
        let is_closer = closest.as_ref().is_none_or(|current| {
            gap.others.len() > current.others.len()
                || (gap.others.len() == current.others.len() && gap.missing.len() < current.missing.len())
        });
        if is_closer {
            closest = Some(gap);
        }
    }
    closest
}

fn found(table: &KeyTable, gap: &Gap) -> Found {
    let missing: Vec<String> = gap.missing.iter().map(|key| format!("`{key}`")).collect();
    Found {
        rule: "repeated-key-table",
        path: table.path.to_string(),
        identity: format!("repeated-key-table:{}:{}", table.name, gap.missing.join(",")),
        symbol: Some(table.name.clone()),
        line: table.line,
        message: format!(
            "`{}` is keyed by the same names as tables in {} other modules ({}), but has no {}. \
             Derive the tables from one registry of these names, so that a new name cannot be missed in one of them.",
            table.name,
            gap.others.len(),
            listed_up_to(&gap.others),
            missing.join(" or ")
        ),
    }
}

pub fn findings(modules: &[Source]) -> Vec<Found> {
    let tables: Vec<KeyTable> = modules
        .iter()
        .flat_map(|module| {
            module
                .definitions
                .iter()
                .flat_map(|part| key_tables(&module.path, part))
        })
        .filter(|table| table.keys.len() >= MIN_KEYS)
        .collect();
    let sets = full_sets(&tables);
    tables
        .iter()
        .filter(|table| table.uniform && !table.checked)
        .filter_map(|table| Some(found(table, &closest_gap(table, &sets)?)))
        .collect()
}
