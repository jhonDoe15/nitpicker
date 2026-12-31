//! The limits of a class: its methods, its fields and how many classes it extends in a row.
use super::{LIMITS, Limit, Over, threshold};
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::identity::Occurrences;
use crate::project::rows::Row;
use serde_json::Value;
use std::collections::HashMap;

pub struct Class<'c> {
    pub path: &'c str,
    pub name: &'c str,
    pub line: usize,
    pub methods: usize,
    pub fields: usize,
    pub inheritance_depth: usize,
}

/// The findings of one file and limit take turns: the largest stands where the first of them was found.
fn largest_first(found: Vec<Row>) -> Vec<Row> {
    let mut slots: HashMap<(String, String), Vec<usize>> = HashMap::new();
    let ratchet = |row: &Row| row.ratchet.as_ref().map(|ratchet| (ratchet.key.clone(), ratchet.value));
    for (at, row) in found.iter().enumerate() {
        let key = ratchet(row).map_or_default(|(key, _)| key);
        slots.entry((row.path.clone(), key)).or_default().push(at);
    }
    let mut order: Vec<usize> = (0..found.len()).collect();
    for places in slots.into_values() {
        let mut largest = places.clone();
        largest.sort_by_key(|at| std::cmp::Reverse(ratchet(&found[*at]).map(|(_, value)| value)));
        places.iter().zip(largest).for_each(|(place, at)| order[*place] = at);
    }
    let mut found: Vec<Option<Row>> = found.into_iter().map(Some).collect();
    order.into_iter().filter_map(|at| found[at].take()).collect()
}

/// The classes over a limit, in the order given. Classes of the same name in one file are numbered.
pub fn rows(classes: &[Class], thresholds: &Value, exceptions: &Exceptions) -> Vec<Row> {
    let sizes = &LIMITS.sizes;
    let limits: [(&str, &str, &Limit, fn(&Class) -> usize); 3] = [
        ("methods", "classMethods", &sizes.class_methods, |class| class.methods),
        ("fields", "classFields", &sizes.class_fields, |class| class.fields),
        (
            "inheritanceDepth",
            "inheritanceDepth",
            &sizes.inheritance_depth,
            |class| class.inheritance_depth,
        ),
    ];
    let limits = limits.map(|(key, name, limit, value)| (key, threshold(thresholds, name, limit.limit), limit, value));
    let mut named = Occurrences::default();
    let mut found = Vec::new();
    for class in classes {
        let (path, name) = (class.path, class.name);
        let occurrence = named.next(&format!("{path}\0{name}"));
        let label = format!("Class {name}");
        let over = limits
            .iter()
            .map(|(key, most, limit, value)| (key, *most, limit, value(class)))
            .filter(|(_, most, limit, value)| value > most && !exceptions.excepts(&limit.rule, &[path]));
        found.extend(over.map(|(key, most, limit, value)| {
            Over {
                path,
                identity: format!("{key}:{name}:occurrence:{occurrence}:{value}"),
                key: (*key).to_string(),
                value,
                limit: most,
                text: &limit.text,
                values: &[("name", &label)],
                advice: [None; 2],
                offered: Entry {
                    rule: &limit.rule,
                    path,
                    ..Entry::default()
                },
            }
            .row()
            .line(class.line)
        }));
    }
    largest_first(found)
}
