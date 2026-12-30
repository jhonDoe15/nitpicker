//! Shared code that only one feature uses, directly or through other shared code.
use super::{Feature, Role, Roles};
use crate::project::by_code_units;
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::rows::Row;
use std::collections::{HashMap, HashSet, VecDeque};

const RULE: &str = "shared-used-by-one-feature";

/// The files that import a file, tests left out.
#[derive(Default)]
pub struct Importers<'g>(HashMap<&'g str, HashSet<&'g str>>);

impl<'g> Importers<'g> {
    pub fn add(&mut self, from: &'g str, to: &'g str) {
        self.0.entry(to).or_default().insert(from);
    }

    fn of(&self, file: &str) -> impl Iterator<Item = &'g str> {
        self.0.get(file).into_iter().flatten().copied()
    }
}

/// The feature whose code alone leads to the shared file.
fn only_feature(shared: &str, importers: &Importers, roles: &Roles) -> Option<Feature> {
    let mut seen: HashSet<&str> = HashSet::from([shared]);
    let mut open: VecDeque<&str> = VecDeque::from([shared]);
    let mut only: Option<Feature> = None;
    while let Some(file) = open.pop_front() {
        for importer in importers.of(file) {
            if !seen.insert(importer) {
                continue;
            }
            match roles.of(importer) {
                Role::Shared => open.push_back(importer),
                Role::Other => return None,
                Role::Feature(feature) => match &only {
                    Some(known) if known.directory != feature.directory => return None,
                    Some(_) => {}
                    None => only = Some(feature),
                },
            }
        }
    }
    only
}

/// A finding for each of the files that is shared but used by one feature alone.
pub fn rows(files: &[&str], importers: &Importers, (roles, exceptions): (&Roles, &Exceptions)) -> Vec<Row> {
    let mut shared: Vec<&str> = files
        .iter()
        .copied()
        .filter(|file| roles.of(file) == Role::Shared)
        .collect();
    shared.sort_by(|left, right| by_code_units(left, right));
    let row = |file: &str| {
        let feature = only_feature(file, importers, roles).filter(|_| !exceptions.excepts(RULE, &[file]))?;
        let allowed = format!("Move it into {}/.", feature.directory);
        let entry = Entry {
            rule: RULE,
            path: file,
            ..Entry::default()
        };
        let name = feature.name;
        let message = format!("{file} is used only by feature {name}. {allowed} {}", entry.sentence());
        Some(Row::enforceable(RULE, file, RULE, message).allowed_form(allowed))
    };
    shared.into_iter().filter_map(row).collect()
}
