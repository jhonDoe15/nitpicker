mod access;
mod bound;
mod external;
mod named;

use super::openness::REFLECTION;
use super::owners::{self, Lowered};
use crate::context::state::facts::{Declared, Open};
use crate::engine::report::{Reason, fact_hand_back};
use crate::engine::source::{ParentTable, SourceFile};
use crate::engine::{Language, Options};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::FileScope;
use access::Access;
use external::{External, Hit};
use rayon::prelude::*;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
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

fn open(lowered: &mut Lowered, field: &str, reason: Open) {
    for known in lowered.declared.fields.iter_mut().filter(|known| known.name == field) {
        known.open.get_or_insert(reason);
    }
}

struct Joined {
    owner: usize,
    external: External,
    missed: Vec<String>,
}

fn visit(
    at: usize,
    unit: &Unit,
    accesses: &[Access],
    targets: &HashMap<usize, String>,
    owners: &HashMap<&str, usize>,
    owned: &[Owned],
    units: &[Unit],
) -> Vec<Joined> {
    let mut touched: BTreeMap<usize, Vec<&Access>> = BTreeMap::new();
    for access in accesses {
        let Some(owner) = access.target.as_deref().and_then(|target| owners.get(target)) else {
            continue;
        };
        touched.entry(*owner).or_default().push(access);
    }
    let _parents = ParentTable::of(unit.file.tree.root_node());
    touched
        .into_iter()
        .map(|(owner, accesses)| {
            let Owned { unit: home, lowered } = &owned[owner];
            let own = *home == at;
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
                path: (!own).then_some(units[at].relative.as_str()),
                declaration: own.then_some(lowered.range),
            };
            let external = external::of(&unit.file, targets, &described, &hits);
            let reached = |access: &&&Access| {
                let id = access.node.id();
                external.accounted.contains(&id) || (own && lowered.accounted.contains(&id))
            };
            let written = accesses.iter().filter(|access| access.written);
            let missed = written
                .filter(|access| !reached(access))
                .map(|access| access.name.clone())
                .collect();
            Joined {
                owner,
                external,
                missed,
            }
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
        .map(|(at, unit)| visit(at, unit, &accesses[at], &targets[at], &owners, owned, units))
        .collect();
    for Joined {
        owner,
        external,
        missed,
    } in joined.into_iter().flatten()
    {
        let lowered = &mut owned[owner].lowered;
        for name in missed {
            open(lowered, &name, Open::Unrecognised);
        }
        lowered.declared.bodies.extend(external.bodies);
        lowered.opened.extend(external.opened);
        lowered.shared.extend(external.shared);
        lowered.written.extend(external.written);
    }
}

#[derive(Default)]
struct Unresolved {
    written: HashSet<String>,
    read: HashSet<String>,
}

impl Unresolved {
    fn add(&mut self, accesses: &[Access]) {
        for access in accesses.iter().filter(|access| access.target.is_none()) {
            let names = if access.written {
                &mut self.written
            } else {
                &mut self.read
            };
            names.insert(access.name.clone());
        }
    }
}

pub fn read(request: &Request) -> (Vec<(String, Vec<Declared>)>, Vec<Value>) {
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
    let bound = bound::classes(&project, &scoped);
    let unread: Vec<&String> = request.other.iter().chain(&broken).collect();
    let mentions = named::Mentions::of(request.project, &unread, units.iter().map(|unit| &unit.file), &fields);
    let mut anywhere = Unresolved::default();
    let local: Vec<Unresolved> = accesses
        .iter()
        .map(|unit| {
            anywhere.add(unit);
            let mut local = Unresolved::default();
            local.add(unit);
            local
        })
        .collect();
    let published: HashSet<&str> = request.published.iter().map(String::as_str).collect();
    let mut states: Vec<(String, Vec<Declared>)> =
        units.iter().map(|unit| (unit.relative.clone(), Vec::new())).collect();
    for Owned { unit, mut lowered, .. } in owned {
        let relative = &states[unit].0;
        let exposed = published.contains(relative.as_str());
        let reflected = mentions.reflected(&lowered.declared.name);
        let data = lowered.full_name.as_ref().is_some_and(|name| bound.contains(name));
        for field in &mut lowered.declared.fields {
            let info = lowered.full_name.as_deref().and_then(|name| project.index.get(name));
            let flags = info.and_then(|info| info.fields.iter().find(|known| known.name == field.name));
            let private = flags.is_some_and(|known| known.is_private);
            let shown = flags.is_none_or(|known| known.flags & named::EXPOSED != 0);
            let unresolved = if private { &local[unit] } else { &anywhere };
            if unresolved.read.contains(&field.name) {
                lowered.shared.insert(field.name.clone());
            }
            let reason = if unresolved.written.contains(&field.name) {
                Some(Open::UnknownReceiver)
            } else if mentions.unread(&field.name) || (exposed && shown) {
                Some(Open::Visible)
            } else if data && !flags.is_some_and(|known| known.flags & named::STATIC != 0) {
                Some(Open::Serialized)
            } else {
                let outside = reflected || (!private && mentions.quoted(&field.name));
                outside.then_some(Open::Reflective)
            };
            field.open = field.open.or(reason);
        }
        states[unit].1.push(lowered.finish());
    }
    let hand_backs = broken
        .iter()
        .map(|file| fact_hand_back(file, Reason::Unparsed, None))
        .collect();
    (states, hand_backs)
}

pub(super) fn reflective(file: &SourceFile) -> bool {
    REFLECTION
        .iter()
        .chain(&["getFields", "getField("])
        .any(|name| file.text.contains(name))
}
