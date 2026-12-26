//! What the rest of a project does to a class: the uses of its fields in other files, and what leaves a field open.
use super::access::Access;
use super::external::{self, External, Hit};
use super::{Owned, Unit, named};
use crate::context::state::facts::Open;
use crate::context::state::java::owners::Lowered;
use crate::engine::source::ParentTable;
use crate::java::types::index::TypeIndex;
use std::collections::{BTreeMap, HashMap, HashSet};

/// What one file does to a class.
pub struct Joined {
    pub owner: usize,
    external: External,
    missed: Vec<String>,
}

impl Joined {
    pub fn add_to(self, lowered: &mut Lowered) {
        for name in self.missed {
            for known in lowered.declared.fields.iter_mut().filter(|known| known.name == name) {
                known.open.get_or_insert(Open::Unrecognised);
            }
        }
        lowered.declared.bodies.extend(self.external.bodies);
        lowered.opened.extend(self.external.opened);
        lowered.shared.extend(self.external.shared);
        lowered.written.extend(self.external.written);
    }
}

pub struct Visit<'a> {
    pub at: usize,
    pub unit: &'a Unit,
    pub targets: &'a HashMap<usize, String>,
    pub owned: &'a [Owned],
}

impl Visit<'_> {
    pub fn joined(&self, accesses: &[Access], owners: &HashMap<&str, usize>) -> Vec<Joined> {
        let mut touched: BTreeMap<usize, Vec<&Access>> = BTreeMap::new();
        for access in accesses {
            let owner = access.target.as_deref().and_then(|target| owners.get(target));
            if let Some(owner) = owner {
                touched.entry(*owner).or_default().push(access);
            }
        }
        let _parents = ParentTable::of(self.unit.file.tree.root_node());
        let touched = touched.into_iter();
        touched.map(|(owner, accesses)| self.one(owner, &accesses)).collect()
    }

    fn one(&self, owner: usize, accesses: &[&Access]) -> Joined {
        let Owned { unit: home, lowered } = &self.owned[owner];
        let own = *home == self.at;
        let hits: Vec<Hit> = accesses
            .iter()
            .map(|access| Hit {
                node: access.node,
                name: access.name.clone(),
            })
            .collect();
        let described = external::Owner {
            name: &lowered.declared.name,
            full_name: lowered.full_name.as_deref().unwrap_or_default(),
            path: (!own).then_some(self.unit.relative.as_str()),
            declaration: own.then_some(lowered.range),
        };
        let external = external::of(&self.unit.file, self.targets, &described, &hits);
        let reached = |access: &Access| {
            let id = access.node.id();
            external.accounted.contains(&id) || (own && lowered.accounted.contains(&id))
        };
        let missed = accesses.iter().filter(|access| access.written && !reached(access));
        let missed = missed.map(|access| access.name.clone()).collect();
        Joined {
            owner,
            external,
            missed,
        }
    }
}

/// The names that uses with no known class write and read.
#[derive(Default)]
pub struct Unresolved {
    written: HashSet<String>,
    read: HashSet<String>,
}

impl Unresolved {
    pub fn of<'a, 't: 'a>(accesses: impl IntoIterator<Item = &'a Access<'t>>) -> Unresolved {
        let mut found = Unresolved::default();
        for access in accesses.into_iter().filter(|access| access.target.is_none()) {
            let names = if access.written {
                &mut found.written
            } else {
                &mut found.read
            };
            names.insert(access.name.clone());
        }
        found
    }
}

/// What the project says about a field outside the uses that name its class.
pub struct Elsewhere<'a> {
    pub index: &'a TypeIndex,
    pub bound: HashSet<String>,
    pub mentions: named::Mentions,
    pub anywhere: Unresolved,
    pub local: Vec<Unresolved>,
}

impl Elsewhere<'_> {
    /// Marks the fields of a class in the given file that code out of sight can read or change.
    pub fn close(&self, lowered: &mut Lowered, unit: usize, exposed: bool) {
        let info = lowered.full_name.as_deref().and_then(|name| self.index.get(name));
        let reflected = self.mentions.reflected(&lowered.declared.name);
        let data = lowered.full_name.as_ref().is_some_and(|name| self.bound.contains(name));
        for field in &mut lowered.declared.fields {
            let known = info.and_then(|info| info.fields.iter().find(|known| known.name == field.name));
            let private = known.is_some_and(|known| known.is_private);
            let shown = known.is_none_or(|known| known.flags & named::EXPOSED != 0);
            let unresolved = if private { &self.local[unit] } else { &self.anywhere };
            if unresolved.read.contains(&field.name) {
                lowered.shared.insert(field.name.clone());
            }
            let reason = if unresolved.written.contains(&field.name) {
                Some(Open::UnknownReceiver)
            } else if self.mentions.unread(&field.name) || (exposed && shown) {
                Some(Open::Visible)
            } else if data && known.is_none_or(|known| known.flags & named::STATIC == 0) {
                Some(Open::Serialized)
            } else {
                let outside = reflected || (!private && self.mentions.quoted(&field.name));
                outside.then_some(Open::Reflective)
            };
            field.open = field.open.or(reason);
        }
    }
}
