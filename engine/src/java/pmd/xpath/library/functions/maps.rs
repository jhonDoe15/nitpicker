//! Functions on maps and arrays.
use super::super::super::value::{Item, Seq};
use super::Call;
use std::sync::Arc;

impl Call<'_, '_, '_> {
    pub fn on_maps(&self) -> Option<Seq> {
        Some(match self.key() {
            ("map:get", 2) => self.value_of_key().unwrap_or(Seq::Empty),
            ("map:contains", 2) => Seq::flag(self.value_of_key().is_some()),
            ("map:keys", 1) => {
                let entries = self.entries().unwrap_or_default();
                Seq::from(entries.iter().map(|(key, _)| key.clone()).collect())
            }
            ("map:size", 1) => self
                .entries()
                .map_or(Seq::Empty, |entries| Seq::whole(entries.len() as i64)),
            ("map:put", 3) => self.with_entry().unwrap_or(Seq::Empty),
            ("map:merge", 1 | 2) => self.merged(),
            ("map:entry", 2) => match self.atom(0) {
                Some(key) => Seq::One(Item::Map(Arc::new(vec![(key, self.arguments[1].clone())]))),
                None => Seq::Empty,
            },
            ("array:of", 1) => {
                let members = self.arguments[0].items().iter().map(|item| Seq::One(item.clone()));
                Seq::One(Item::Array(Arc::new(members.collect())))
            }
            ("array:size", 1) => match self.first(0) {
                Some(Item::Array(members)) => Seq::whole(members.len() as i64),
                _ => Seq::Empty,
            },
            _ => return None,
        })
    }

    /// The entries of the map in the first argument.
    fn entries(&self) -> Option<&[(Item, Seq)]> {
        match self.first(0)? {
            Item::Map(entries) => Some(entries),
            _ => None,
        }
    }

    fn value_of_key(&self) -> Option<Seq> {
        let (entries, key) = (self.entries()?, self.atom(1)?);
        let (_, value) = entries.iter().find(|(known, _)| self.machine.same(known, &key))?;
        Some(value.clone())
    }

    /// The map with the entry of the other two arguments, in place of one with the same key.
    fn with_entry(&self) -> Option<Seq> {
        let (entries, key) = (self.entries()?, self.atom(1)?);
        let others = entries.iter().filter(|(known, _)| !self.machine.same(known, &key));
        let mut entries: Vec<(Item, Seq)> = others.cloned().collect();
        entries.push((key, self.arguments[2].clone()));
        Some(Seq::One(Item::Map(Arc::new(entries))))
    }

    /// One map of all the maps; the first one with a key gives its value.
    fn merged(&self) -> Seq {
        let mut merged: Vec<(Item, Seq)> = Vec::new();
        let maps = self.arguments[0].items().iter().filter_map(|item| match item {
            Item::Map(entries) => Some(entries),
            _ => None,
        });
        for (key, value) in maps.flat_map(|entries| entries.iter()) {
            if !merged.iter().any(|(known, _)| self.machine.same(known, key)) {
                merged.push((key.clone(), value.clone()));
            }
        }
        Seq::One(Item::Map(Arc::new(merged)))
    }
}
