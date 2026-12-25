use super::entries::Stored;
use super::{Archived, Slot, anonymous};
use crate::java::types::model::ClassInfo;
use rustc_hash::FxHashMap;
use std::sync::PoisonError;
use std::sync::{Arc, Mutex};

pub(super) type ByName = FxHashMap<Arc<str>, usize>;

#[derive(Default)]
pub(super) struct ClassNames {
    pub(super) own: FxHashMap<Arc<str>, Slot>,
    pub(super) jdk: Option<Arc<Archived>>,
}

pub(super) enum Known<'a> {
    Ready(&'a ClassInfo),
    Later(&'a Arc<Stored>),
}

impl<'a> From<&'a Slot> for Known<'a> {
    fn from(slot: &'a Slot) -> Known<'a> {
        match slot {
            Slot::Ready(class) => Known::Ready(class),
            Slot::Later(stored) => Known::Later(stored),
        }
    }
}

impl Archived {
    pub(super) fn names(&self) -> &ByName {
        self.by_name.get_or_init(|| {
            let mut found = ByName::with_capacity_and_hasher(self.classes.len(), Default::default());
            for (at, (name, _)) in self
                .classes
                .iter()
                .enumerate()
                .filter(|(_, (name, _))| !anonymous(name))
            {
                found.entry(name.clone()).or_insert(at);
            }
            found
        })
    }

    pub(super) fn position(&self, name: &str) -> Option<usize> {
        self.names().get(name).copied()
    }
}

type Merged = (Vec<Arc<Archived>>, Arc<Archived>);

static MERGED: Mutex<Option<Merged>> = Mutex::new(None);

pub(super) fn merged(listings: Vec<Arc<Archived>>) -> Arc<Archived> {
    if let [only] = listings.as_slice() {
        return only.clone();
    }
    let mut kept = MERGED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((parts, whole)) = kept.as_ref()
        && parts.len() == listings.len()
        && parts
            .iter()
            .zip(&listings)
            .all(|(part, listing)| Arc::ptr_eq(part, listing))
    {
        return whole.clone();
    }
    let classes = listings
        .iter()
        .flat_map(|listing| listing.classes.iter().cloned())
        .collect();
    let whole = Arc::new(Archived {
        classes,
        ..Archived::default()
    });
    *kept = Some((listings, whole.clone()));
    whole
}

impl ClassNames {
    pub(super) fn get(&self, name: &str) -> Option<Known<'_>> {
        self.own.get(name).map(Known::from).or_else(|| {
            let jdk = self.jdk.as_ref()?;
            Some(Known::Later(&jdk.classes[jdk.position(name)?].1))
        })
    }

    pub(super) fn contains_key(&self, name: &str) -> bool {
        self.own.contains_key(name) || self.jdk.as_ref().is_some_and(|jdk| jdk.position(name).is_some())
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&Arc<str>, Known<'_>)> {
        let below = self
            .jdk
            .iter()
            .flat_map(|jdk| jdk.names().iter().map(|(name, at)| (name, &jdk.classes[*at].1)));
        let below = below.filter(|(name, _)| !self.own.contains_key(*name));
        self.own
            .iter()
            .map(|(name, slot)| (name, slot.into()))
            .chain(below.map(|(name, stored)| (name, Known::Later(stored))))
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = &Arc<str>> {
        self.iter().map(|(name, _)| name)
    }
}
