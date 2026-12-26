mod access;
mod bound;
mod external;
mod named;
mod outside;

use super::openness::REFLECTION;
use super::owners::{self, Lowered};
use crate::context::state::facts::Declared;
use crate::engine::report::{Reason, fact_hand_back};
use crate::engine::source::{ParentTable, SourceFile};
use crate::engine::{Language, Options};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::FileScope;
use access::Access;
use outside::{Elsewhere, Joined, Unresolved, Visit};
use rayon::prelude::*;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub struct Request<'a> {
    pub project: &'a Path,
    pub files: Vec<String>,
    pub published: Vec<String>,
    pub other: Vec<String>,
    pub options: Options,
}

struct Unit {
    relative: String,
    file: SourceFile,
    scope: FileScope,
}

fn unit(request: &Request, relative: &str) -> Option<Unit> {
    let java = crate::java::Java;
    let inside = crate::context::command::inside(relative);
    let file = crate::engine::runner::parse_in(&request.project.join(relative), &java, request.options.encoding)
        .filter(|_| inside)
        .filter(|file| crate::engine::guard::within_limit(&file.tree))
        .filter(|file| !java.broken(file))?;
    Some(Unit {
        relative: relative.to_string(),
        scope: FileScope::of(&file),
        file,
    })
}

struct Owned {
    unit: usize,
    lowered: Lowered,
}

fn targets(accesses: &[Access]) -> HashMap<usize, String> {
    accesses
        .iter()
        .filter_map(|access| Some((access.node.id(), access.target.clone()?)))
        .collect()
}

fn lower(units: &[Unit], targets: &[HashMap<usize, String>], project: &JavaProject) -> Vec<Owned> {
    units
        .par_iter()
        .zip(targets)
        .enumerate()
        .flat_map_iter(|(at, (unit, targets))| {
            let project = owners::Project {
                scope: &unit.scope,
                targets,
                index: &project.index,
            };
            let found = owners::lowered(&unit.file, Some(&project));
            found.into_iter().map(move |lowered| Owned { unit: at, lowered })
        })
        .collect()
}

fn join(owned: &mut [Owned], units: &[Unit], accesses: &[Vec<Access>], targets: &[HashMap<usize, String>]) {
    let names = owned
        .iter()
        .enumerate()
        .filter_map(|(at, one)| Some((one.lowered.full_name.as_deref()?, at)));
    let owners: HashMap<&str, usize> = names.collect();
    let joined: Vec<Vec<Joined>> = units
        .par_iter()
        .enumerate()
        .map(|(at, unit)| {
            let visit = Visit {
                at,
                unit,
                targets: &targets[at],
                owned,
            };
            visit.joined(&accesses[at], &owners)
        })
        .collect();
    for joined in joined.into_iter().flatten() {
        let lowered = &mut owned[joined.owner].lowered;
        joined.add_to(lowered);
    }
}

pub fn read(request: &Request) -> (Vec<(String, Vec<Declared>)>, Vec<Value>) {
    let (units, broken) = parsed(request);
    let files: Vec<SourceFile> = units.iter().map(|unit| unit.file.clone()).collect();
    let project: JavaProject = crate::java::types::project::build(&files, &request.options);
    let fields = named::fields(units.iter().map(|unit| &unit.file));
    let accesses: Vec<Vec<Access>> = units
        .par_iter()
        .map(|unit| {
            let _parents = ParentTable::of(unit.file.tree.root_node());
            access::of(&project.index, &unit.file, &unit.scope, &fields)
        })
        .collect();
    let targets: Vec<HashMap<usize, String>> = accesses.iter().map(|unit| targets(unit)).collect();
    let mut owned = lower(&units, &targets, &project);
    join(&mut owned, &units, &accesses, &targets);
    let scoped: Vec<(&SourceFile, &FileScope)> = units.iter().map(|unit| (&unit.file, &unit.scope)).collect();
    let unread: Vec<&String> = request.other.iter().chain(&broken).collect();
    let elsewhere = Elsewhere {
        index: &project.index,
        bound: bound::classes(&project, &scoped),
        mentions: named::Mentions::of(request.project, &unread, units.iter().map(|unit| &unit.file), &fields),
        anywhere: Unresolved::of(accesses.iter().flatten()),
        local: accesses.iter().map(Unresolved::of).collect(),
    };
    let published: HashSet<&str> = request.published.iter().map(String::as_str).collect();
    let mut states: Vec<(String, Vec<Declared>)> =
        units.iter().map(|unit| (unit.relative.clone(), Vec::new())).collect();
    for Owned { unit, mut lowered } in owned {
        let (relative, declared) = &mut states[unit];
        elsewhere.close(&mut lowered, unit, published.contains(relative.as_str()));
        declared.push(lowered.finish());
    }
    let hand_backs = broken
        .iter()
        .map(|file| fact_hand_back(file, Reason::Unparsed, None))
        .collect();
    (states, hand_backs)
}

/// The files that parse, and the names of those that do not.
fn parsed(request: &Request) -> (Vec<Unit>, Vec<String>) {
    let parsed: Vec<Result<Unit, String>> = request
        .files
        .par_iter()
        .map(|relative| {
            let parsed = crate::engine::guard::file(super::super::PASS, relative, || unit(request, relative));
            parsed.ok().flatten().ok_or_else(|| relative.clone())
        })
        .collect();
    let (mut units, mut broken) = (Vec::new(), Vec::new());
    for one in parsed {
        match one {
            Ok(unit) => units.push(unit),
            Err(relative) => broken.push(relative),
        }
    }
    (units, broken)
}

pub(super) fn reflective(file: &SourceFile) -> bool {
    REFLECTION
        .iter()
        .chain(&["getFields", "getField("])
        .any(|name| file.text.contains(name))
}
