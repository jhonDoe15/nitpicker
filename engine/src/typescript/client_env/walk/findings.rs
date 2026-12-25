//! The findings of a run: one for a variable and line, and one for each statement that stops a module from loading.
use super::super::apps::App;
use super::super::code::live::Found;
use super::super::code::load::values::Cause;
use super::super::code::reads::Kind;
use super::super::message::{Subject, message};
use crate::cli::typescript::shown;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

type Place = (usize, usize);

/// A statement that throws while its module loads: the variable it is reported for, and the others it needs.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Crash {
    at: Found,
    others: Vec<(String, Place, String)>,
}

impl Crash {
    pub fn of(causes: Vec<Cause>) -> Option<Crash> {
        let mut seen = HashSet::new();
        let mut causes = causes.into_iter().filter(|cause| seen.insert(cause.name.clone()));
        let Cause {
            name,
            file,
            place,
            source,
        } = causes.next()?;
        let others = causes.map(|cause| (cause.file, cause.place, cause.name)).collect();
        Some(Crash {
            at: Found {
                file,
                place,
                name,
                kind: Kind::Throws,
                source,
            },
            others,
        })
    }
}

/// A finding is known by its file, place and variable.
#[derive(Default)]
pub struct Findings(pub BTreeMap<(String, Place, String), String>);

fn through(file: &str, origin: &Path, project: &Path) -> String {
    let client = shown(origin, project);
    match shown(Path::new(file), project) == client {
        true => String::new(),
        false => format!(" through `{client}`"),
    }
}

impl Findings {
    /// A read that gives the browser nothing.
    pub fn read(&mut self, app: &App, project: &Path, origin: &Path, found: Found) {
        let file = shown(Path::new(&found.file), project);
        if found.kind == Kind::Computed && self.0.keys().any(|(at, place, _)| *at == file && *place == found.place) {
            return;
        }
        let through = through(&found.file, origin, project);
        let subject = Subject {
            name: &found.name,
            kind: found.kind,
            source: found.source,
            others: &[],
        };
        self.0
            .entry((file, found.place, found.name.clone()))
            .or_insert_with(|| message(&subject, app, &through));
    }

    /// The crash says all there is to fix, so the reads that it comes from are not reported again.
    pub fn crash(&mut self, app: &App, project: &Path, origin: &Path, Crash { at, others }: &Crash) {
        let file = shown(Path::new(&at.file), project);
        for (other, place, name) in others {
            self.0.remove(&(shown(Path::new(other), project), *place, name.clone()));
        }
        self.0.retain(|(known, place, name), _| {
            *known != file || *place != at.place && (place.0 != at.place.0 || *name != at.name)
        });
        let names: Vec<&str> = others.iter().map(|(_, _, name)| name.as_str()).collect();
        let through = through(&at.file, origin, project);
        let subject = Subject {
            name: &at.name,
            kind: at.kind,
            source: at.source,
            others: &names,
        };
        self.0
            .insert((file, at.place, at.name.clone()), message(&subject, app, &through));
    }

    /// Keeps the first of several reads of one variable on one line.
    pub fn settle(&mut self) {
        let mut seen = HashSet::new();
        self.0
            .retain(|(file, place, name), _| seen.insert((file.clone(), place.0, name.clone())));
    }
}
