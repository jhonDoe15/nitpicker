//! Which class a class extends: the names of a module, followed through imports and exports.
use crate::typescript::ParsedFile;
use crate::typescript::structure::limits::parsed::Facts;
use crate::typescript::structure::project::links::Links;
use crate::typescript::structure::reuse::modules::{DEFAULT_EXPORT, Exports, Import, exports, imports};
use oxc_ast::ast::{BindingPattern, Declaration, ExportDefaultDeclarationKind, Statement};
use std::collections::{HashMap, HashSet};

const WHOLE: &str = "*";

enum Export {
    Local(String),
    From { specifier: String, name: String },
}

/// What the names of a module mean.
#[derive(Default)]
pub struct Names {
    /// The module and the name there of each imported name.
    imports: HashMap<String, (String, String)>,
    exports: HashMap<String, Export>,
    /// The modules all of whose exports are exported again.
    stars: Vec<String>,
}

fn imported(imports: Vec<Import>) -> HashMap<String, (String, String)> {
    let mut found = HashMap::new();
    for import in imports {
        let from = |name: &str| (import.specifier.clone(), name.to_string());
        let named = import.named.iter().map(|name| (&name.local, from(&name.imported)));
        let whole = import.namespace_name.iter().map(|local| (local, from(WHOLE)));
        let default = import.default_name.iter().map(|local| (local, from(DEFAULT_EXPORT)));
        let names = named.chain(whole).chain(default);
        found.extend(names.map(|(local, meaning)| (local.clone(), meaning)));
    }
    found
}

/// The names that the declaration of an `export` gives to classes.
fn declared(statement: &Statement) -> Vec<(String, String)> {
    let same = |name: &str| (name.to_string(), name.to_string());
    match statement {
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::ClassDeclaration(class) => class.id.iter().map(|id| same(&id.name)).collect(),
            Declaration::VariableDeclaration(variables) => {
                let names = variables.declarations.iter().map(|declarator| &declarator.id);
                let names = names.filter_map(|pattern| match pattern {
                    BindingPattern::BindingIdentifier(id) => Some(same(&id.name)),
                    _ => None,
                });
                names.collect()
            }
            _ => Vec::new(),
        },
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::ClassDeclaration(class) => (class.id.iter())
                .map(|id| (DEFAULT_EXPORT.to_string(), id.name.to_string()))
                .collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

impl Names {
    pub fn of(file: &ParsedFile) -> Names {
        let Exports { locals, reexports, .. } = exports(file);
        let declared = file.program.body.iter().flat_map(declared);
        let locals = locals.into_iter().map(|export| (export.exported, export.local));
        let mut names = Names {
            imports: imported(imports(file)),
            exports: (declared.chain(locals))
                .map(|(exported, local)| (exported, Export::Local(local)))
                .collect(),
            stars: Vec::new(),
        };
        for reexport in reexports {
            let specifier = reexport.specifier;
            if reexport.star {
                names.stars.push(specifier);
                continue;
            }
            names.exports.extend(reexport.names.into_iter().map(|name| {
                let specifier = specifier.clone();
                let from = Export::From {
                    specifier,
                    name: name.imported,
                };
                (name.exported, from)
            }));
        }
        names
    }
}

/// A class by its file and its place among the classes there.
type Place<'p> = (&'p str, usize);

pub struct Classes<'c> {
    pub files: HashMap<&'c str, &'c Facts>,
    pub links: &'c Links,
}

/// A name to look up: as the module uses it, or as it exports it. `members` are read of it.
#[derive(Clone, Eq, Hash, PartialEq)]
struct Step {
    file: String,
    name: String,
    members: Vec<String>,
    is_exported: bool,
}

impl<'c> Classes<'c> {
    fn exported(&self, specifier: &str, from: &str, name: &str) -> Option<Step> {
        Some(Step {
            file: self.links.target(specifier, from).place()?,
            name: name.to_string(),
            members: Vec::new(),
            is_exported: true,
        })
    }

    /// Where the name leads that a module imports.
    fn through_import(&self, step: &Step, names: &Names) -> Option<Step> {
        let (specifier, imported) = names.imports.get(&step.name)?;
        match (imported.as_str(), step.members.as_slice()) {
            (WHOLE, [member]) => self.exported(specifier, &step.file, member),
            (WHOLE, _) => None,
            (name, []) => self.exported(specifier, &step.file, name),
            _ => None,
        }
    }

    /// Where the name leads that a module exports: to what it calls so, or to the modules it exports again.
    fn through_export(&self, step: &Step, names: &Names) -> Vec<Step> {
        match names.exports.get(&step.name) {
            Some(Export::Local(name)) => vec![Step {
                name: name.clone(),
                is_exported: false,
                ..step.clone()
            }],
            Some(Export::From { specifier, name }) => self.exported(specifier, &step.file, name).into_iter().collect(),
            None => (names.stars.iter())
                .filter_map(|specifier| self.exported(specifier, &step.file, &step.name))
                .collect(),
        }
    }

    /// The last class that the module calls so.
    fn local(&self, step: &Step) -> Option<Place<'c>> {
        let (file, facts) = self.files.get_key_value(step.file.as_str())?;
        let named = |class: &super::measures::Measure| class.name.as_ref() == Some(&step.name);
        let at = facts.classes.iter().rposition(named)?;
        step.members.is_empty().then_some((*file, at))
    }

    /// The class of the project that a class extends.
    fn base(&self, (file, at): Place) -> Option<Place<'c>> {
        let base = self.files[file].classes[at].base.as_deref()?;
        let mut parts = base.split('.').map(String::from);
        let mut pending = vec![Step {
            file: file.to_string(),
            name: parts.next()?,
            members: parts.collect(),
            is_exported: false,
        }];
        let mut seen = HashSet::new();
        let mut next = 0;
        while let Some(step) = pending.get(next).cloned() {
            next += 1;
            let Some(facts) = self.files.get(step.file.as_str()) else {
                continue;
            };
            if !seen.insert(step.clone()) {
                continue;
            }
            if step.is_exported {
                pending.extend(self.through_export(&step, &facts.names));
            } else if let Some(found) = self.local(&step) {
                return Some(found);
            } else {
                pending.extend(self.through_import(&step, &facts.names));
            }
        }
        None
    }

    /// How many classes extend another from this one up. A class that extends itself is counted once.
    pub fn depth(&self, class: Place<'c>) -> usize {
        let extends = |(file, at): Place| self.files[file].classes[at].extends;
        let mut chain = vec![class];
        while let Some(base) = chain
            .last()
            .filter(|last| extends(**last))
            .and_then(|last| self.base(*last))
        {
            if chain.contains(&base) {
                break;
            }
            chain.push(base);
        }
        chain.into_iter().filter(|class| extends(*class)).count()
    }
}
