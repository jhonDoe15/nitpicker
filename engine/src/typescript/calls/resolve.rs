use super::Request;
use super::scan::Scanned;
use super::sites::IMPORTED;
use crate::context::calls::{Argument, Call, Use};
use crate::typescript::context::module::Export;
use crate::typescript::resolve::Modules;
use std::collections::{HashMap, HashSet};

pub(super) enum Target {
    Project(Vec<usize>),
    Library,
    Unknown,
}

pub(super) struct Project<'p> {
    pub request: &'p Request<'p>,
    pub files: &'p [Scanned],
    pub at: HashMap<&'p str, usize>,
}

fn is_local(source: &str) -> bool {
    ["./", "../", "/", "#", "~/", "@/"].iter().any(|start| source.starts_with(start)) || source == "." || source == ".."
}

pub(super) fn package_of(source: &str) -> String {
    let parts = if source.starts_with('@') { 2 } else { 1 };
    source.split('/').take(parts).collect::<Vec<_>>().join("/")
}

impl Project<'_> {
    pub fn target(&self, from: usize, source: &str) -> Target {
        let containing = self.request.project.join(&self.files[from].file);
        if let Some(found) = Modules::shared().followed(source, &containing) {
            let relative = found.strip_prefix(self.request.project).ok();
            let relative = relative.map(|path| path.to_string_lossy().replace('\\', "/"));
            return match relative.and_then(|path| self.at.get(path.as_str()).copied()) {
                Some(at) => Target::Project(vec![at]),
                None => Target::Unknown,
            };
        }
        let name = package_of(source);
        if let Some(package) = self.request.packages.iter().find(|package| package.name == name) {
            let entries: Vec<usize> =
                package.entries.iter().filter_map(|entry| self.at.get(entry.as_str()).copied()).collect();
            return if source == name && !entries.is_empty() { Target::Project(entries) } else { Target::Unknown };
        }
        if is_local(source) { Target::Unknown } else { Target::Library }
    }

    pub fn origin(&self, file: usize, name: &str, seen: &mut HashSet<(usize, String)>) -> Option<(usize, String)> {
        if !seen.insert((file, name.to_string())) {
            return None;
        }
        let exports = &self.files[file].exports;
        for export in exports {
            match export {
                Export::Local { exported, local } if exported == name => return Some((file, local.clone())),
                Export::From { exported: Some(exported), imported: Some(imported), source } if exported == name => {
                    let Target::Project(targets) = self.target(file, source) else { return None };
                    return targets.into_iter().find_map(|target| self.origin(target, imported, seen));
                }
                _ => {}
            }
        }
        exports.iter().find_map(|export| {
            let Export::From { exported: None, source, .. } = export else { return None };
            let Target::Project(targets) = self.target(file, source) else { return None };
            targets.into_iter().find_map(|target| self.origin(target, name, seen))
        })
    }

    pub fn namespace(&self, file: usize, name: &str) -> Option<Vec<usize>> {
        let (file, local) = self.origin(file, name, &mut HashSet::new()).unwrap_or((file, name.to_string()));
        self.files[file].exports.iter().find_map(|export| {
            let Export::From { exported: Some(exported), imported: None, source } = export else { return None };
            let Target::Project(targets) = self.target(file, source) else { return None };
            (*exported == local).then_some(targets)
        })
    }

    pub fn function(&self, file: usize, name: &str) -> Option<(usize, usize)> {
        let (file, local) = self.origin(file, name, &mut HashSet::new())?;
        self.files[file].top.get(&local).map(|at| (file, *at))
    }

    pub fn shown(&self, file: usize, seen: &mut HashSet<usize>, into: &mut Vec<(usize, usize)>) {
        if !seen.insert(file) {
            return;
        }
        for export in &self.files[file].exports {
            match export {
                Export::Local { local, .. } => into.extend(self.files[file].top.get(local).map(|at| (file, *at))),
                Export::From { imported: Some(imported), source, .. } => {
                    if let Target::Project(targets) = self.target(file, source) {
                        into.extend(targets.into_iter().filter_map(|target| self.function(target, imported)));
                    }
                }
                Export::From { imported: None, source, .. } => {
                    if let Target::Project(targets) = self.target(file, source) {
                        targets.into_iter().for_each(|target| self.shown(target, seen, into));
                    }
                }
            }
        }
    }

    pub fn all_shown(&self, file: usize) -> Vec<(usize, usize)> {
        let mut into = Vec::new();
        self.shown(file, &mut HashSet::new(), &mut into);
        into
    }

    pub fn constant(&self, from: usize, written: &str) -> Option<String> {
        let Some(rest) = written.strip_prefix(IMPORTED) else { return Some(written.to_string()) };
        let mut parts = rest.split(IMPORTED);
        let (source, name, member) = (parts.next()?, parts.next()?, parts.next());
        let Target::Project(targets) = self.target(from, source) else { return None };
        let (file, local) = targets.into_iter().find_map(|at| self.origin(at, name, &mut HashSet::new()))?;
        let found = &self.files[file];
        match member {
            Some(member) => found.enums.contains(&local).then(|| format!("{local}.{member}")),
            None => found.constants.get(&local).and_then(|value| self.constant(file, value)),
        }
    }

    pub fn settle(&self, from: usize, call: &mut Call) {
        for argument in &mut call.args {
            if let Argument::Constant { value } = argument {
                match self.constant(from, value) {
                    Some(found) => *value = found,
                    None => *argument = Argument::Opaque,
                }
            }
        }
        let settle = |value: &mut Option<String>| *value = value.take().and_then(|found| self.constant(from, &found));
        if let Some(catch) = &mut call.catch {
            settle(&mut catch.substitute);
        }
        for found in &mut call.uses {
            match found {
                Use::Default { value, .. } => settle(value),
                Use::Method { constants, .. } => constants.iter_mut().for_each(settle),
                Use::Passed { into, file, others, .. } => {
                    others.iter_mut().for_each(settle);
                    let Some(source) = file.as_deref().and_then(|file| file.strip_prefix(IMPORTED)) else { continue };
                    *file = match self.target(from, source) {
                        Target::Project(targets) => targets
                            .into_iter()
                            .find_map(|at| self.origin(at, into, &mut HashSet::new()))
                            .map(|(at, _)| self.files[at].file.clone()),
                        _ => None,
                    };
                }
                _ => {}
            }
        }
    }
}
