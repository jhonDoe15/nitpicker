//! The classes an index knows by name: the ones put into it, then those of its class path and of the JDK.
use super::entries::{Archived, Stored};
use super::layer::{Entries, Layer, outer};
use crate::java::types::model::ClassInfo;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

#[derive(Default)]
pub(super) struct ClassNames {
    pub(super) own: FxHashMap<Arc<str>, ClassInfo>,
    entries: Entries,
    /// The look-up over the entries, made on the first ask after a change to them.
    layer: OnceLock<Arc<Layer>>,
}

pub(super) enum Known<'a> {
    Ready(&'a ClassInfo),
    Later(&'a Arc<Stored>),
}

impl ClassNames {
    pub(super) fn get(&self, name: &str) -> Option<Known<'_>> {
        if let Some(class) = self.own.get(name) {
            return Some(Known::Ready(class));
        }
        self.stored(name).map(Known::Later)
    }

    fn layer(&self) -> &Layer {
        self.layer.get_or_init(|| Layer::of(&self.entries))
    }

    fn stored(&self, name: &str) -> Option<&Arc<Stored>> {
        Some(self.layer().get(name)?.0)
    }

    /// Changes the entries.
    pub(super) fn entries(&mut self) -> &mut Entries {
        self.layer.take();
        &mut self.entries
    }

    pub(super) fn contains_key(&self, name: &str) -> bool {
        self.own.contains_key(name) || self.stored(name).is_some()
    }

    /// Whether the name is known only from an entry SpotBugs cannot load.
    pub(super) fn is_hidden(&self, name: &str) -> bool {
        self.hides() && !self.own.contains_key(name) && self.layer().get(name).is_some_and(|(_, hidden)| hidden)
    }

    pub(super) fn hides(&self) -> bool {
        !self.entries.hidden.is_empty()
    }

    pub(super) fn listed(&self) -> usize {
        self.layer().listed()
    }

    /// Whether the class file is the one its name stands for.
    pub(super) fn wins(&self, name: &str, stored: &Arc<Stored>) -> bool {
        matches!(self.get(name), Some(Known::Later(found)) if Arc::ptr_eq(found, stored))
    }

    /// The entries of the class path, then those of the JDK, each with whether it is the JDK's.
    pub(super) fn parts(&self) -> impl Iterator<Item = (&Arc<Archived>, bool)> {
        let Entries { path, jdk, hidden } = &self.entries;
        let path = path.iter().chain(hidden).map(|part| (part, false));
        path.chain(jdk.iter().map(|part| (part, true)))
    }

    /// The names of the classes inside the outer classes at any depth, each once. A class whose own outer class is not
    /// listed, like `A.1.Inner` in an anonymous class, counts too when the class around that one does.
    pub(super) fn nested_in<'a>(&'a self, outers: &'a HashSet<String>) -> FxHashSet<&'a str> {
        let mut own: FxHashMap<&str, Vec<&str>> = FxHashMap::default();
        for name in self.own.keys() {
            own.entry(outer(name)).or_default().push(name);
        }
        let inside = |name: &str| {
            let put = own.get(name).into_iter().flatten().copied();
            put.chain(self.layer().inside(name)).collect::<Vec<&str>>()
        };
        let mut found = FxHashSet::default();
        let mut pending: Vec<&str> = outers.iter().map(String::as_str).collect();
        while let Some(next) = pending.pop() {
            pending.extend(inside(next).into_iter().filter(|name| found.insert(*name)));
        }
        let holds = |name: &&str| outers.contains(outer(name)) || found.contains(outer(name));
        let below: Vec<&str> = own.keys().copied().chain(self.layer().outers()).filter(holds).collect();
        found.extend(below.into_iter().flat_map(inside));
        found
    }

    /// The names of the classes directly inside a package or an outer class, each once.
    pub(super) fn inside(&self, name: &str) -> FxHashSet<&str> {
        let own = self.own.keys().map(|name| &**name);
        own.filter(|inner| outer(inner) == name)
            .chain(self.layer().inside(name))
            .collect()
    }

    #[cfg(test)]
    pub(super) fn iter(&self) -> impl Iterator<Item = (&Arc<str>, Known<'_>)> {
        let own = self.own.iter().map(|(name, class)| (name, Known::Ready(class)));
        let listed = self.parts().flat_map(|(part, _)| &part.classes);
        let wins = listed.filter(|(name, stored)| self.wins(name, stored));
        own.chain(wins.map(|(name, stored)| (name, Known::Later(stored))))
    }
}
