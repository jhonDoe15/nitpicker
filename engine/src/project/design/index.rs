//! The facts of a project by id, and how messages name what is in them.
use super::facts::{Callable, Facts, Type, TypeKind};
use crate::engine::collation::locale_compare;
use crate::project::facts::Role;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cmp::Ordering;
use std::hash::Hash;

const LISTED: usize = 4;

pub struct Index<'f> {
    /// The types and callables of production modules.
    pub types: Vec<&'f Type>,
    pub callables: Vec<&'f Callable>,
    tests: FxHashSet<&'f str>,
    type_by_id: FxHashMap<&'f str, &'f Type>,
    callable_by_id: FxHashMap<&'f str, &'f Callable>,
    members: FxHashMap<&'f str, Vec<&'f Callable>>,
}

impl<'f> Index<'f> {
    pub fn new(facts: &'f Facts) -> Index<'f> {
        let tests: FxHashSet<&str> = (facts.modules.iter())
            .filter(|module| module.role == Role::Test)
            .map(|module| module.file.as_str())
            .collect();
        let mut members: FxHashMap<&str, Vec<&Callable>> = FxHashMap::default();
        for callable in &facts.callables {
            if let Some(owner) = &callable.owner {
                members.entry(owner).or_default().push(callable);
            }
        }
        Index {
            types: (facts.types.iter())
                .filter(|item| !tests.contains(item.file.as_str()))
                .collect(),
            callables: (facts.callables.iter())
                .filter(|item| !tests.contains(item.file.as_str()))
                .collect(),
            type_by_id: facts.types.iter().map(|item| (item.id.as_str(), item)).collect(),
            callable_by_id: facts.callables.iter().map(|item| (item.id.as_str(), item)).collect(),
            members,
            tests,
        }
    }

    pub fn find_type(&self, id: &str) -> Option<&'f Type> {
        self.type_by_id.get(id).copied()
    }

    pub fn find_callable(&self, id: &str) -> Option<&'f Callable> {
        self.callable_by_id.get(id).copied()
    }

    pub fn owner(&self, callable: &Callable) -> Option<&'f Type> {
        self.find_type(callable.owner.as_deref()?)
    }

    /// All callables of a type or module, those of tests too.
    pub fn members(&self, owner: &str) -> &[&'f Callable] {
        self.members.get(owner).map_or(&[], Vec::as_slice)
    }

    pub fn is_production(&self, file: &str) -> bool {
        !self.tests.contains(file)
    }

    pub fn is_published(&self, callable: &Callable) -> bool {
        callable.published || self.owner(callable).is_some_and(|owner| owner.published)
    }

    /// The type and those above it, nearest first.
    pub fn lineage(&self, from: &'f Type) -> Vec<&'f Type> {
        let mut found = vec![from];
        let mut seen = FxHashSet::from_iter([from.id.as_str()]);
        let mut next = 0;
        while let Some(current) = found.get(next) {
            next += 1;
            for parent in current.supertypes.iter().filter_map(|id| self.find_type(id)) {
                if seen.insert(&parent.id) {
                    found.push(parent);
                }
            }
        }
        found
    }

    pub fn name(&self, callable: &Callable) -> String {
        match self.owner(callable) {
            Some(owner) if owner.kind != TypeKind::Module => format!("{}.{}", owner.name, callable.name),
            _ => callable.name.clone(),
        }
    }

    /// The name of a callable with its place.
    pub fn site(&self, callable: &Callable) -> String {
        format!("{} ({}:{})", self.name(callable), callable.file, callable.line)
    }
}

/// The order places are listed in. The first one carries the finding.
pub fn by_place(left: (&str, usize), right: (&str, usize)) -> Ordering {
    locale_compare(left.0, right.0).then(left.1.cmp(&right.1))
}

pub fn listed_to<Text: AsRef<str>>(limit: usize, sites: &[Text]) -> String {
    let shown: Vec<&str> = sites.iter().take(limit).map(AsRef::as_ref).collect();
    match sites.len().saturating_sub(limit) {
        0 => shown.join(", "),
        rest => format!("{} and {rest} more", shown.join(", ")),
    }
}

pub fn listed<Text: AsRef<str>>(sites: &[Text]) -> String {
    listed_to(LISTED, sites)
}

/// Names as code: `a`, `b` and `c`.
pub fn quoted<Text: AsRef<str>>(names: &[Text]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{}`", name.as_ref())).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// The items with one key together, in the order the first of each comes up.
pub fn grouped<K: Eq + Hash, T>(items: impl IntoIterator<Item = (K, T)>) -> Vec<Vec<T>> {
    let mut places: FxHashMap<K, usize> = FxHashMap::default();
    let mut groups: Vec<Vec<T>> = Vec::new();
    for (key, item) in items {
        let place = *places.entry(key).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[place].push(item);
    }
    groups
}
