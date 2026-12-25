use super::shapes::binding::getters;
use super::shapes::{Key, Property};
use crate::java::index::query::View;
use crate::java::index::summary::{Symbol, squashed};
use std::collections::{HashMap, HashSet};

const READ_KEYS_BY_NAME: [&str; 5] = [
    "org/springframework/core/env/",
    "org/springframework/boot/context/properties/bind/Binder",
    "org/springframework/context/EnvironmentAware",
    "org/springframework/context/annotation/ConditionContext",
    "org/springframework/boot/env/",
];

pub struct Mentioned<'a> {
    view: &'a View<'a>,
    classes: HashMap<Symbol, HashSet<Symbol>>,
    lookups: HashSet<Symbol>,
    expressions: HashSet<Symbol>,
    starts: HashSet<Symbol>,
}

impl<'a> Mentioned<'a> {
    pub fn read(view: &'a View<'a>) -> Mentioned<'a> {
        let names = &view.index.names;
        let mut found = Mentioned {
            view,
            classes: HashMap::new(),
            lookups: HashSet::new(),
            expressions: HashSet::new(),
            starts: HashSet::new(),
        };
        for module in view.index.modules.values() {
            for (class, key) in &module.settings.keys {
                found.classes.entry(*key).or_default().insert(*class);
            }
            found.expressions.extend(&module.settings.expressions);
            found.starts.extend(&module.settings.starts);
            for reference in &module.references {
                let target = names.text(reference.target);
                if READ_KEYS_BY_NAME.iter().any(|known| target.starts_with(known)) {
                    let from = names.text(reference.from);
                    found.lookups.extend(names.find(from.split('#').next().unwrap_or(from)));
                }
            }
        }
        found
    }

    pub fn names(&self, property: &Property) -> bool {
        let names = &self.view.index.names;
        let read = |name: &str| names.find(name).is_some_and(|name| self.expressions.contains(&name));
        read(&property.field)
            || getters(&property.field).iter().any(|name| read(name))
            || property.keys.iter().any(|key| self.names_key(key))
    }

    fn holding(&self, word: &str) -> Option<&HashSet<Symbol>> {
        self.view
            .index
            .names
            .find(word)
            .and_then(|word| self.classes.get(&word))
    }

    fn names_key(&self, Key { text: key, prefix }: &Key) -> bool {
        let whole = squashed(key);
        if self.holding(&whole).is_some() || (key.contains("[]") && self.names_item(key)) {
            return true;
        }
        let split = |at: usize| Some((self.holding(whole.get(..at)?)?, self.holding(whole.get(at..)?)?));
        if (1..whole.len())
            .filter_map(split)
            .any(|(start, rest)| !start.is_disjoint(rest))
        {
            return true;
        }
        let ends = key
            .match_indices('.')
            .filter(|(at, _)| at >= prefix)
            .map(|(at, _)| squashed(&key[..at]));
        ends.into_iter().any(|start| {
            let begun = self
                .view
                .index
                .names
                .find(&start)
                .is_some_and(|start| self.starts.contains(&start));
            begun
                || self
                    .holding(&start)
                    .is_some_and(|classes| !classes.is_disjoint(&self.lookups))
        })
    }

    fn names_item(&self, key: &str) -> bool {
        let Some((start, rest)) = key.split_once("[]") else {
            return false;
        };
        let (start, leaf) = (squashed(start), squashed(rest.rsplit('.').next().unwrap_or(rest)));
        let names = &self.view.index.names;
        self.classes
            .keys()
            .map(|word| names.text(*word))
            .any(|word| word.len() > start.len() + leaf.len() && word.starts_with(&start) && word.ends_with(&leaf))
    }
}
