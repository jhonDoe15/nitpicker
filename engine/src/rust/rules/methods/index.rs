use super::{BEHIND, FIELD, Facts, METHOD, OPENED, RESULT, STEP, TYPE};
use crate::rust::bindings::{base, head};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const OPENS: &[&str] = &["unwrap", "expect", "unwrap_or_default"];
const KEEPS: &[&str] = &[
    "as_ref",
    "as_mut",
    "as_deref",
    "as_deref_mut",
    "clone",
    "borrow",
    "to_owned",
    "by_ref",
];
const MAYBE: &[&str] = &["Option", "Result"];
const HOLDS: &[&str] = &[
    "actix_web::web::Data",
    "axum::extract::State",
    "axum::extract::Extension",
    "axum::Extension",
];

#[derive(Default)]
pub struct Index<'f> {
    fields: HashMap<(&'f str, &'f str), &'f str>,
    returns: HashMap<&'f str, &'f str>,
    declared: HashSet<&'f str>,
    twice: HashSet<&'f str>,
    traits: HashSet<&'f str>,
    implemented: HashMap<&'f str, Vec<Option<&'f str>>>,
    read_through: HashSet<&'f str>,
}

fn first_argument(kind: &str) -> Option<&str> {
    let inside = kind.split_once('<')?.1.rsplit_once('>')?.0;
    let mut depth = 0usize;
    let end = inside.find(|letter: char| {
        match letter {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        letter == ',' && depth == 0
    });
    Some(inside[..end.unwrap_or(inside.len())].trim())
}

fn open(kind: &str) -> Option<&str> {
    let kind = kind.trim_start_matches('&').trim();
    (MAYBE.contains(&base(kind)) || HOLDS.contains(&head(kind)))
        .then(|| first_argument(kind))
        .flatten()
}

fn named(kind: &str) -> &str {
    let mut at = kind;
    while HOLDS.contains(&head(at)) {
        let Some(inner) = first_argument(at.trim_start_matches('&')) else {
            break;
        };
        at = inner;
    }
    head(at)
}

fn behind(kind: &str) -> Option<&str> {
    let named = named(kind);
    let bounds = named.strip_prefix(BEHIND).or_else(|| named.strip_prefix("impl "))?;
    Some(
        bounds
            .trim_start_matches('(')
            .split(['+', '<', ')'])
            .next()
            .unwrap_or_default()
            .trim(),
    )
}

impl<'f> Index<'f> {
    pub fn of(files: impl Iterator<Item = &'f Arc<Facts>>) -> Index<'f> {
        let mut index = Index::default();
        for facts in files {
            index.fields.extend(
                facts
                    .fields
                    .iter()
                    .map(|((on, name), kind)| ((on.as_str(), name.as_str()), kind.as_str())),
            );
            index
                .returns
                .extend(facts.returns.iter().map(|(key, kind)| (key.as_str(), kind.as_str())));
            for key in &facts.declared {
                if !index.declared.insert(key) {
                    index.twice.insert(key);
                }
            }
            index.traits.extend(facts.traits.iter().map(String::as_str));
            for (named, by) in &facts.implemented {
                index.implemented.entry(named).or_default().push(by.as_deref());
            }
            index.read_through.extend(facts.read_through.iter().map(String::as_str));
        }
        index
    }

    fn known(&self, key: &str) -> Option<&'f str> {
        self.declared.get(key).copied().filter(|key| !self.twice.contains(key))
    }

    fn method(&self, kind: &str, name: &str) -> Option<&'f str> {
        let owner = match behind(kind) {
            Some(named) => match self.implemented.get(named).map(Vec::as_slice) {
                Some([Some(only)]) if self.traits.contains(named) => *only,
                _ => return None,
            },
            None => named(kind),
        };
        self.known(&format!("{owner}::{name}"))
    }

    fn step(&self, kind: String, step: &str) -> Option<String> {
        if step == OPENED {
            return open(&kind).map(str::to_string);
        }
        if let Some(name) = step.strip_prefix(FIELD) {
            return self.fields.get(&(named(&kind), name)).map(|kind| (*kind).to_string());
        }
        let name = step.strip_prefix(METHOD)?;
        if let Some(key) = self.method(&kind, name) {
            return self.returns.get(key).map(|kind| (*kind).to_string());
        }
        let own = self.declared.contains(format!("{}::{name}", named(&kind)).as_str());
        match name {
            _ if own => None,
            _ if OPENS.contains(&name) => open(&kind).map(str::to_string),
            _ if KEEPS.contains(&name) => Some(kind),
            _ => None,
        }
    }

    pub fn field(&self, owner: &str, name: &str) -> Option<&'f str> {
        self.fields.get(&(owner, name)).copied()
    }

    pub fn resolve(&self, called: &str) -> Option<String> {
        if !called.contains(STEP) {
            return Some(called.to_string());
        }
        let (on, name) = called.rsplit_once(STEP)?;
        let mut steps = on.split(STEP);
        let start = steps.next()?;
        let kind = match start.strip_prefix(TYPE) {
            Some(kind) => kind.to_string(),
            None => self.returns.get(self.known(start.strip_prefix(RESULT)?)?)?.to_string(),
        };
        let kind = steps.try_fold(kind, |kind, step| self.step(kind, step))?;
        self.method(&kind, name.strip_prefix(METHOD)?).map(str::to_string)
    }
}
