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
use external::Hit;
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
    Some(Unit { relative: relative.to_string(), scope: FileScope::of(&file), file })
}

struct Owned {
    unit: usize,
    lowered: Lowered,
}

type Found<'a, 't> = HashMap<&'a str, Vec<(usize, Vec<&'a Access<'t>>)>>;

fn by_owner<'a, 't>(accesses: &'a [Vec<Access<'t>>]) -> Found<'a, 't> {
    let mut found: Found = HashMap::new();
    for (at, unit) in accesses.iter().enumerate() {
        for access in unit {
            let Some(target) = access.target.as_deref() else { continue };
            let units = found.entry(target).or_default();
            match units.last_mut().filter(|(last, _)| *last == at) {
                Some((_, hits)) => hits.push(access),
                None => units.push((at, vec![access])),
            }
        }
    }
    found
}

fn lower(units: &[Unit], accesses: &[Vec<Access>]) -> Vec<Owned> {
    units
        .par_iter()
        .zip(accesses)
        .enumerate()
        .flat_map_iter(|(at, (unit, accesses))| {
            let targets: HashMap<usize, String> =
                accesses.iter().filter_map(|access| Some((access.node.id(), access.target.clone()?))).collect();
            let project = owners::Project { scope: &unit.scope, targets: &targets };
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

fn join(owned: &mut Owned, units: &[Unit], found: &Found) {
    let Some(full_name) = owned.lowered.full_name.as_deref() else { return };
    let Some(touched) = found.get(full_name) else { return };
    for (at, accesses) in touched {
        let unit = &units[*at];
        let own = *at == owned.unit;
        let hits: Vec<Hit> =
            accesses.iter().map(|access| Hit { node: access.node, name: access.name.clone() }).collect();
        let range = own.then_some(owned.lowered.range);
        let path = (!own).then_some(unit.relative.as_str());
        let mut external = external::of(&unit.file, path, &owned.lowered.declared.name, range, &hits);
        if own {
            external.accounted.extend(&owned.lowered.accounted);
        }
        let _parents = ParentTable::of(unit.file.tree.root_node());
        for access in accesses.iter().filter(|access| access.written) {
            if !external.accounted.contains(&access.node.id()) {
                open(&mut owned.lowered, &access.name, Open::Unrecognised);
            }
        }
        owned.lowered.declared.bodies.extend(external.bodies);
        owned.lowered.opened.extend(external.opened);
        owned.lowered.shared.extend(external.shared);
        owned.lowered.written.extend(external.written);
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
    let mut owned = lower(&units, &accesses);
    let found = by_owner(&accesses);
    owned.par_iter_mut().for_each(|one| join(one, &units, &found));
    let scoped: Vec<(&SourceFile, &FileScope)> = units.iter().map(|unit| (&unit.file, &unit.scope)).collect();
    let bound = bound::classes(&project, &scoped);
    let unread: Vec<&String> = request.other.iter().chain(&broken).collect();
    let mentions = named::Mentions::of(request.project, &unread, units.iter().map(|unit| &unit.file), &fields);
    let (mut written, mut read) = (HashSet::new(), HashSet::new());
    for access in accesses.iter().flatten().filter(|access| access.target.is_none()) {
        let names = if access.written { &mut written } else { &mut read };
        names.insert(access.name.clone());
    }
    let published: HashSet<&str> = request.published.iter().map(String::as_str).collect();
    let mut states: Vec<(String, Vec<Declared>)> =
        units.iter().map(|unit| (unit.relative.clone(), Vec::new())).collect();
    for Owned { unit, mut lowered, .. } in owned {
        lowered.opened.extend(written.iter().map(|name| (name.clone(), Open::UnknownReceiver)));
        lowered.shared.extend(read.iter().cloned());
        let relative = &states[unit].0;
        let exposed = published.contains(relative.as_str());
        let reflected = mentions.reflected(&lowered.declared.name);
        let data = lowered.full_name.as_ref().is_some_and(|name| bound.contains(name));
        for field in &mut lowered.declared.fields {
            let info = lowered.full_name.as_deref().and_then(|name| project.index.get(name));
            let flags = info.and_then(|info| info.fields.iter().find(|known| known.name == field.name));
            let private = flags.is_some_and(|known| known.is_private);
            let shown = flags.is_none_or(|known| known.flags & named::EXPOSED != 0);
            let reason = if mentions.unread(&field.name) || (exposed && shown) {
                Some(Open::Visible)
            } else if data && !flags.is_some_and(|known| known.flags & named::STATIC != 0) {
                Some(Open::Serialized)
            } else {
                let outside = !private && (mentions.quoted(&field.name) || reflected);
                outside.then_some(Open::Reflective)
            };
            field.open = field.open.or(reason);
        }
        states[unit].1.push(lowered.finish());
    }
    let hand_backs = broken.iter().map(|file| fact_hand_back(file, Reason::Unparsed, None)).collect();
    (states, hand_backs)
}

pub(super) fn reflective(file: &SourceFile) -> bool {
    REFLECTION.iter().chain(&["getFields", "getField("]).any(|name| file.text.contains(name))
}
