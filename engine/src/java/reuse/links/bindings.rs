//! What the names one file reads stand for.
use super::{Entry, Index, Target, last_segment, parent_of, visible};
use crate::java::members::ImportEntry;
use crate::project::by_code_units;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct Bindings<'e> {
    pub index: &'e Index<'e>,
    pub entry: &'e Entry<'e>,
    /// The names of the types the file declares, at any depth.
    pub declared_types: HashSet<&'e str>,
    pub member_names: HashSet<&'e str>,
    /// The places of the definitions of each name.
    pub by_name: HashMap<&'e str, Vec<usize>>,
    /// The path of each import that leads out of the project, by the name it has here.
    pub external: HashMap<&'e str, &'e str>,
    /// The packages outside the project that the file imports whole.
    pub stars: Option<String>,
    top_level: HashSet<&'e str>,
    explicit: HashMap<&'e str, Vec<Target<'e>>>,
    known: RefCell<HashMap<&'e str, Rc<[Target<'e>]>>>,
}

fn local_name(import: &ImportEntry) -> &str {
    import.alias.as_deref().unwrap_or_else(|| last_segment(&import.path))
}

fn renamed<'e>(name: &str, local: &'e str) -> Option<&'e str> {
    (name != local).then_some(local)
}

/// What an import of one name brings in; nothing when it leads out of the project.
fn imported<'e>(index: &Index<'e>, import: &'e ImportEntry, module: &str) -> Vec<Target<'e>> {
    let (name, parent) = (last_segment(&import.path), parent_of(&import.path));
    let local = local_name(import);
    let target = |file| Target {
        file,
        name: name.into(),
        alias: renamed(name, local),
        is_type: false,
    };
    if let Some(file) = index.type_file(&import.path, module) {
        return vec![Target {
            is_type: true,
            ..target(file)
        }];
    }
    let is_top_level = index.declared(parent, name).iter().any(|place| !place.is_type);
    if is_top_level {
        let places = index.top_level(parent, name, module);
        return places.into_iter().map(|place| target(place.file)).collect();
    }
    let member = index.member_owner(parent).and_then(|owner| {
        let file = index.type_file(owner, module)?;
        Some(Target {
            file,
            name: Cow::Owned(format!("{}.{name}", last_segment(owner))),
            alias: Some(local),
            is_type: false,
        })
    });
    member.into_iter().collect()
}

impl<'e> Bindings<'e> {
    pub fn of(index: &'e Index<'e>, entry: &'e Entry<'e>) -> Bindings<'e> {
        let parsed = &entry.parsed;
        let mut explicit: HashMap<&str, Vec<Target>> = HashMap::new();
        let mut external = HashMap::new();
        for import in parsed.imports.iter().filter(|import| !import.wildcard) {
            let targets = imported(index, import, entry.module);
            if targets.is_empty() {
                external.insert(local_name(import), import.path.as_str());
            } else {
                explicit.entry(local_name(import)).or_default().extend(targets);
            }
        }
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        for (at, definition) in parsed.definitions.iter().enumerate() {
            by_name.entry(definition.name).or_default().push(at);
        }
        let wildcards = parsed.imports.iter().filter(|import| import.wildcard);
        let mut stars: Vec<&str> = wildcards
            .map(|import| import.path.as_str())
            .filter(|path| !index.packages.contains_key(path))
            .collect();
        stars.sort_by(|left, right| by_code_units(left, right));
        let top_level = parsed
            .definitions
            .iter()
            .filter(|definition| definition.owner.is_none());
        Bindings {
            index,
            entry,
            declared_types: parsed.declared_types.iter().copied().collect(),
            member_names: parsed.member_names.iter().map(String::as_str).collect(),
            by_name,
            external,
            stars: (!stars.is_empty()).then(|| stars.join(",")),
            top_level: top_level.map(|definition| definition.name).collect(),
            explicit,
            known: RefCell::default(),
        }
    }

    /// The names of the file's package come before those of a package it imports whole.
    fn implicit(&self, local: &'e str) -> Vec<Target<'e>> {
        let Entry { file, module, parsed } = self.entry;
        let wildcards = parsed
            .imports
            .iter()
            .filter(|import| import.wildcard && !import.is_static);
        let packages = [parsed.package_name.as_str()]
            .into_iter()
            .chain(wildcards.map(|import| import.path.as_str()));
        for package in packages {
            let others = self.index.declared(package, local).iter().copied();
            let places = visible(others.filter(|place| place.file != *file), module);
            if !places.is_empty() {
                let target = |place: super::Place<'e>| Target {
                    file: place.file,
                    name: local.into(),
                    alias: None,
                    is_type: place.is_type,
                };
                return places.into_iter().map(target).collect();
            }
        }
        Vec::new()
    }

    /// What a name stands for in other files; nothing for one the file declares or that leads out of the project.
    pub fn targets(&self, local: &'e str) -> Rc<[Target<'e>]> {
        if let Some(known) = self.known.borrow().get(local) {
            return Rc::clone(known);
        }
        let targets: Rc<[Target]> = if self.declared_types.contains(local) {
            Rc::default()
        } else if let Some(targets) = self.explicit.get(local) {
            targets.as_slice().into()
        } else if self.top_level.contains(local) {
            Rc::default()
        } else {
            self.implicit(local).into()
        };
        self.known.borrow_mut().insert(local, Rc::clone(&targets));
        targets
    }
}
