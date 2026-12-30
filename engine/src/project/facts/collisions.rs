//! `exported-name-collision`: a module that imports one name from two modules that define it differently.
use super::{Context, Definition, Import, Name, Role, Said, Source, WHOLE, finding, listed};
use crate::project::by_code_units;
use crate::project::rows::Row;
use std::collections::{HashMap, HashSet};

const RULE: &str = "exported-name-collision";
const FIX: &str = "Rename one, or alias both imports.";

/// All definitions of one name in a module.
struct Merged {
    key: String,
    is_overload: bool,
    line: usize,
}

#[derive(Default)]
struct Entry<'f> {
    definitions: HashMap<&'f str, Merged>,
    /// The label of the definition by the name it is exported by.
    exports: HashMap<&'f str, &'f str>,
    reexports: Vec<&'f Import>,
}

/// Where a name is defined: the module and the label there.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Origin<'f> {
    path: &'f str,
    label: &'f str,
}

struct Index<'f>(HashMap<&'f str, Entry<'f>>);

/// The name a re-export takes from its target for `name`.
pub fn passed_on<'f>(entry: &'f Name, name: &'f str) -> Option<&'f str> {
    if entry.name == WHOLE && entry.alias.is_none() {
        return Some(name);
    }
    let is_meant = name == WHOLE || entry.alias.as_deref().unwrap_or(&entry.name) == name;
    is_meant.then_some(&*entry.name)
}

fn merged<'f>(definitions: &'f [Definition]) -> HashMap<&'f str, Merged> {
    let mut found: HashMap<&'f str, Merged> = HashMap::new();
    for definition in definitions {
        let key = definition.key();
        found
            .entry(definition.label())
            .and_modify(|known| {
                known.key = format!("{}+{key}", known.key);
                known.is_overload &= definition.overloads;
            })
            .or_insert_with(|| Merged {
                key: key.to_string(),
                is_overload: definition.overloads,
                line: definition.line,
            });
    }
    found
}

impl<'f> Index<'f> {
    fn of(sources: &'f [Source], imports: &'f [Import]) -> Index<'f> {
        let entry = |source: &'f Source| {
            let names = |definition: &'f Definition| {
                (definition.exports().iter()).map(|name| (name.as_str(), definition.label()))
            };
            let entry = Entry {
                definitions: merged(&source.definitions),
                exports: source.definitions.iter().flat_map(names).collect(),
                reexports: Vec::new(),
            };
            (source.path.as_str(), entry)
        };
        let mut index: HashMap<&str, Entry> = sources.iter().map(entry).collect();
        for import in imports
            .iter()
            .filter(|import| import.reexport && import.role != Role::Test)
        {
            index.entry(&import.from).or_default().reexports.push(import);
        }
        Index(index)
    }

    fn definition(&self, origin: Origin) -> &Merged {
        &self.0[origin.path].definitions[origin.label]
    }

    /// The definition that `name` of the module `path` stands for, through re-exports.
    fn origin(&self, path: &'f str, name: &'f str) -> Option<Origin<'f>> {
        let mut seen = HashSet::new();
        let mut open = vec![(path, name)];
        let mut at = 0;
        while let Some(&step) = open.get(at) {
            at += 1;
            let (path, name) = step;
            if !seen.insert(step) || name == WHOLE {
                continue;
            }
            let Some(entry) = self.0.get(path) else {
                continue;
            };
            if let Some(label) = entry.exports.get(name) {
                return Some(Origin { path, label });
            }
            for reexport in &entry.reexports {
                let names = reexport.names.iter().filter_map(|entry| passed_on(entry, name));
                open.extend(names.map(|name| (reexport.to.as_str(), name)));
            }
        }
        None
    }
}

/// A name that one module takes from several.
#[derive(Default)]
struct Taken<'f> {
    keeps_name: bool,
    origins: Vec<Origin<'f>>,
}

fn collisions_in<'f>(imports: &[&'f Import], index: &Index<'f>, context: &Context) -> Vec<(&'f str, Vec<Origin<'f>>)> {
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut found: Vec<(&str, Taken)> = Vec::new();
    for import in imports {
        for entry in import.names.iter().filter(|entry| entry.name != WHOLE) {
            let name = entry.name.as_str();
            let origin = (index.origin(&import.to, name)).filter(|origin| {
                !index.definition(*origin).is_overload && !context.exceptions.excepts(RULE, &[origin.path])
            });
            let Some(origin) = origin else {
                continue;
            };
            let place = *places.entry(name).or_insert_with(|| {
                found.push((name, Taken::default()));
                found.len() - 1
            });
            let taken = &mut found[place].1;
            taken.keeps_name |= entry.alias.as_ref().is_none_or(|alias| alias == name);
            if !taken.origins.contains(&origin) {
                taken.origins.push(origin);
            }
        }
    }
    let kept = found.into_iter().filter(|(_, taken)| taken.keeps_name);
    kept.map(|(name, taken)| (name, taken.origins)).collect()
}

/// A definition that collides, with the modules it does so with and the first importer of both.
struct Collision<'f> {
    origin: Origin<'f>,
    name: &'f str,
    importer: &'f str,
    others: HashSet<&'f str>,
}

fn collisions<'f>(index: &Index<'f>, imports: &'f [Import], context: &Context) -> Vec<Collision<'f>> {
    let mut by_importer: HashMap<&str, Vec<&Import>> = HashMap::new();
    let counted = imports
        .iter()
        .filter(|import| !import.reexport && !import.conditional && !import.reference && import.role != Role::Test);
    for import in counted {
        by_importer.entry(&import.from).or_default().push(import);
    }
    let mut importers: Vec<&str> = by_importer.keys().copied().collect();
    importers.sort_by(|left, right| by_code_units(left, right));
    let mut places: HashMap<(&str, &str), usize> = HashMap::new();
    let mut found: Vec<Collision> = Vec::new();
    for importer in importers {
        for (name, origins) in collisions_in(&by_importer[importer], index, context) {
            for origin in &origins {
                let key = &index.definition(*origin).key;
                let others = origins.iter().filter(|other| index.definition(**other).key != *key);
                let others: Vec<&str> = others.map(|other| other.path).collect();
                if others.is_empty() {
                    continue;
                }
                let place = *places.entry((origin.path, name)).or_insert_with(|| {
                    found.push(Collision {
                        origin: *origin,
                        name,
                        importer,
                        others: HashSet::new(),
                    });
                    found.len() - 1
                });
                found[place].origin = *origin;
                found[place].others.extend(others);
            }
        }
    }
    found
}

/// `fix_for` says what to do about a collision in an importer when that is not what other languages do.
pub fn name_collisions(
    sources: &[Source],
    imports: &[Import],
    context: &Context,
    fix_for: impl Fn(&str) -> Option<String>,
) -> Vec<Row> {
    let index = Index::of(sources, imports);
    let row = |collision: Collision| {
        let Collision {
            origin,
            name,
            importer,
            others,
        } = collision;
        let mut others: Vec<&str> = others.into_iter().collect();
        others.sort_by(|left, right| by_code_units(left, right));
        let fix = fix_for(importer);
        let said = Said {
            rule: RULE,
            identity: format!("collision:{name}"),
            text: format!(
                "{name} is also exported by {}; {importer} imports both.",
                listed(&others)
            ),
            form: fix.as_deref().unwrap_or(FIX),
        };
        finding(origin.path, said)
            .symbol(name)
            .line(index.definition(origin).line)
    };
    collisions(&index, imports, context).into_iter().map(row).collect()
}
