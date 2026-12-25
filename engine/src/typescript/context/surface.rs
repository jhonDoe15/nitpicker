use super::module::{Declared, Export, Module};
use crate::context::{TypeKind, Visibility};
use crate::typescript::resolve::Modules;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Wanted {
    file: usize,
    name: Option<String>,
    starred: bool,
}

struct Walk<'w> {
    project: &'w Path,
    at: HashMap<&'w str, usize>,
}

impl Walk<'_> {
    fn target(&self, from: &str, source: &str) -> Option<usize> {
        let found = Modules::shared().project_file(source, &self.project.join(from))?;
        let relative = found
            .strip_prefix(self.project)
            .ok()?
            .to_string_lossy()
            .replace('\\', "/");
        self.at.get(relative.as_str()).copied()
    }
}

fn show(module: &mut Module, local: &str) {
    let types = &mut module.units.types;
    for found in module.declared.get(local).into_iter().flatten() {
        let (holder, members) = match *found {
            Declared::Type(at) => (at, 0..types[at].members.len()),
            Declared::Member(at) => (0, at..at + 1),
        };
        let owner = &mut types[holder];
        let first = owner.visibility != Visibility::Exported;
        owner.visibility = Visibility::Exported;
        for member in &mut owner.members[members] {
            if member.visibility != Visibility::Hidden || owner.kind == TypeKind::Module {
                member.visibility = Visibility::Exported;
            }
        }
        if owner.kind == TypeKind::Module && first {
            owner.line = owner.members[match *found {
                Declared::Member(at) => at,
                Declared::Type(_) => 0,
            }]
            .line;
        }
    }
}

pub fn publish(project: &Path, modules: &mut [Module], entries: &HashSet<String>, folders: &HashSet<String>) {
    let names: Vec<String> = modules.iter().map(|module| module.units.file.clone()).collect();
    let walk = Walk {
        project,
        at: names.iter().enumerate().map(|(at, name)| (name.as_str(), at)).collect(),
    };
    let mut queue: Vec<Wanted> = entries
        .iter()
        .filter_map(|entry| walk.at.get(entry.as_str()))
        .map(|&file| Wanted {
            file,
            name: None,
            starred: false,
        })
        .collect();
    queue.sort_by_key(|wanted| wanted.file);
    let mut seen: HashSet<Wanted> = queue.iter().cloned().collect();
    while let Some(wanted) = queue.pop() {
        let mut shown = Vec::new();
        let mut next = Vec::new();
        let module = &modules[wanted.file];
        let file = &module.units.file;
        let asked = |exported: &str| match &wanted.name {
            Some(name) => name == exported,
            None => !(wanted.starred && exported == "default"),
        };
        let named = module.exports.iter().any(|export| match export {
            Export::Local { exported, .. }
            | Export::From {
                exported: Some(exported),
                ..
            } => asked(exported),
            Export::From { exported: None, .. } => false,
        });
        for export in &module.exports {
            match export {
                Export::Local { exported, local } if asked(exported) => shown.push(local.clone()),
                Export::From {
                    exported: Some(exported),
                    imported,
                    source,
                } if asked(exported) => {
                    if let Some(file) = walk.target(file, source) {
                        next.push(Wanted {
                            file,
                            name: imported.clone(),
                            starred: false,
                        });
                    }
                }
                Export::From {
                    exported: None, source, ..
                } if wanted.name.is_none() || !named => {
                    if let Some(file) = walk.target(file, source) {
                        next.push(Wanted {
                            file,
                            name: wanted.name.clone(),
                            starred: true,
                        });
                    }
                }
                _ => {}
            }
        }
        for local in shown {
            show(&mut modules[wanted.file], &local);
        }
        queue.extend(next.into_iter().filter(|wanted| seen.insert(wanted.clone())));
    }
    for module in modules.iter_mut().filter(|module| folders.contains(&module.units.file)) {
        let locals: Vec<String> = module
            .exports
            .iter()
            .filter_map(|export| match export {
                Export::Local { local, .. } => Some(local.clone()),
                Export::From { .. } => None,
            })
            .collect();
        for local in locals {
            show(module, &local);
        }
    }
}
