//! The functions that the names of modules stand for, found through as many modules as it takes.
use super::super::read_module;
use super::{Origin, Place, exported};
use crate::typescript::resolve::{Modules, take_unread};
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_MODULES: usize = 8;

/// A module, a name that it exports, and the method of what that stands for.
type Asked = (PathBuf, String, Option<String>);

/// What names of modules were found to stand for, so that a module is not read again for a name.
#[derive(Default)]
pub struct Exports {
    origins: Mutex<FxHashMap<Asked, Option<Origin>>>,
}

fn asked(source: &str, name: &str, member: Option<&String>, containing: &Path) -> Option<Asked> {
    let file = Modules::shared().followed(source, containing)?;
    Some((file, name.to_string(), member.cloned()))
}

fn read(file: &Path, names: &[Asked]) -> Vec<Option<Origin>> {
    let answers = read_module(file, |module| {
        let answer = |(_, name, member): &Asked| exported(module, name, member.as_deref());
        names.iter().map(answer).collect()
    });
    answers.unwrap_or_else(|| vec![None; names.len()])
}

impl Exports {
    fn origin(&self, asked: &Asked) -> Option<Origin> {
        let known = self.origins.lock().expect("lock").get(asked).cloned();
        known.unwrap_or_else(|| {
            let found = read(&asked.0, std::slice::from_ref(asked)).pop().flatten();
            self.origins.lock().expect("lock").insert(asked.clone(), found.clone());
            found
        })
    }

    /// The function that a value of `file` stands for, also through other modules.
    pub fn place(&self, file: &Path, origin: &Origin) -> Option<Place> {
        self.place_within(file, origin, MAX_MODULES + 1)
    }

    fn place_within(&self, file: &Path, origin: &Origin, left: usize) -> Option<Place> {
        match origin {
            Origin::Here(start) => Some((file.to_path_buf(), *start)),
            Origin::Elsewhere(sources, member) => {
                let left = left.checked_sub(1)?;
                sources.iter().find_map(|(source, name)| {
                    let asked = asked(source, name, member.as_ref(), file)?;
                    self.place_within(&asked.0, &self.origin(&asked)?, left)
                })
            }
        }
    }

    /// Finds what `place` will ask for the origins, with one reading of each module for all the names asked of it.
    pub fn read_ahead<'o>(&self, origins: impl Iterator<Item = (&'o Path, &'o Origin)>) {
        let first = |file: &Path, origin: &Origin| match origin {
            Origin::Elsewhere(sources, member) => {
                let (source, name) = sources.first()?;
                asked(source, name, member.as_ref(), file)
            }
            Origin::Here(_) => None,
        };
        let mut wanted: BTreeSet<Asked> = origins.filter_map(|(file, origin)| first(file, origin)).collect();
        for _ in 0..=MAX_MODULES {
            let known = self.origins.lock().expect("lock");
            wanted.retain(|asked| !known.contains_key(asked));
            drop(known);
            let mut modules: BTreeMap<PathBuf, Vec<Asked>> = BTreeMap::new();
            for asked in std::mem::take(&mut wanted) {
                modules.entry(asked.0.clone()).or_default().push(asked);
            }
            if modules.is_empty() {
                break;
            }
            let answers = modules.into_par_iter().flat_map_iter(|(file, names)| {
                let answers = read(&file, &names);
                take_unread();
                names.into_iter().zip(answers)
            });
            let answers: Vec<(Asked, Option<Origin>)> = answers.collect();
            wanted.extend(
                answers
                    .iter()
                    .filter_map(|(asked, origin)| first(&asked.0, origin.as_ref()?)),
            );
            self.origins.lock().expect("lock").extend(answers);
        }
    }
}
