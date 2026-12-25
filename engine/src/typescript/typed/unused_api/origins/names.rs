//! Every place in production code that uses a function or class, whatever name a file imports it by.
use crate::typescript::typed::unused_api::Analysis;
use crate::typescript::typed::unused_api::imports::symbols_ahead;
use crate::typescript::typed::unused_api::outside::production_files;
use crate::typescript::typed::unused_api::reads::is_member_name;
use crate::typescript::typed::unused_api::references::walked;
use crate::typescript::typed::unused_api::resolve::referenced_symbol;
use crate::typescript::typed::unused_api::syntax::text;
use crate::typescript::types::nodes::{NodeTable, ROOT, parse_handle};
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const DEFAULT: &str = "default";

/// A node of a file.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Place {
    pub path: Rc<str>,
    pub node: u32,
}

impl Place {
    pub fn at(&self, node: u32) -> Place {
        Place { path: self.path.clone(), node }
    }

    pub fn of_handle(handle: &str) -> Option<Place> {
        parse_handle(handle).map(|(node, _, path)| Place { path: path.into(), node })
    }
}

/// What the files of a project import, by the name it is exported by.
#[derive(Default)]
pub struct Names {
    imported: HashMap<String, Vec<Place>>,
    /// The other names that export lists give a name.
    renamed: HashMap<String, Vec<String>>,
    /// `parts.Part`, where `parts` is a namespace import.
    members: HashMap<String, Vec<Place>>,
    /// Declarations of modules that are loaded as a whole, so that their uses have no name to look for.
    opened: HashSet<String>,
}

/// The specifier of a module that `node` loads as a whole.
fn loaded_module(table: &NodeTable, node: u32) -> Option<u32> {
    match table.kind(node) {
        K::NAMESPACE_EXPORT => table.parent(node).and_then(|export| table.child(export, "moduleSpecifier")),
        K::CALL_EXPRESSION => {
            let callee = table.child(node, "expression")?;
            let loads = table.kind(callee) == K::IMPORT_KEYWORD
                || (table.kind(callee) == K::IDENTIFIER && text(table, callee) == "require");
            loads.then(|| table.listed(node, "arguments").first().copied()).flatten()
        }
        _ => None,
    }
}

fn is_closing(table: &NodeTable, name: u32) -> bool {
    table.parent(name).is_some_and(|parent| table.kind(parent) == K::JSX_CLOSING_ELEMENT)
}

impl Names {
    pub fn of_project(analysis: &mut Analysis) -> Result<Names, String> {
        let mut names = Names::default();
        for path in production_files(analysis) {
            names.add(analysis, &path)?;
        }
        Ok(names)
    }

    fn add(&mut self, analysis: &mut Analysis, path: &str) -> Result<(), String> {
        let table = analysis.table(path)?;
        let path: Rc<str> = path.into();
        let mut namespaces = HashSet::new();
        for node in (ROOT..table.count()).filter(|node| !table.is_reparsed(*node)) {
            let named = |property: &str| table.child(node, property).map(|name| (text(&table, name), name));
            match table.kind(node) {
                K::IMPORT_CLAUSE => {
                    let local = table.child(node, "name");
                    let places = self.imported.entry(DEFAULT.to_string()).or_default();
                    places.extend(local.map(|node| Place { path: path.clone(), node }));
                }
                K::IMPORT_SPECIFIER => {
                    let (Some(local), Some((name, _))) =
                        (table.child(node, "name"), named("propertyName").or_else(|| named("name")))
                    else {
                        continue;
                    };
                    self.imported.entry(name).or_default().push(Place { path: path.clone(), node: local });
                }
                K::EXPORT_SPECIFIER => {
                    if let (Some((own, _)), Some((other, _))) = (named("propertyName"), named("name")) {
                        self.renamed.entry(own).or_default().push(other);
                    }
                }
                K::EXPORT_ASSIGNMENT => {
                    if let Some((own, _)) = named("expression").filter(|(name, _)| !name.is_empty()) {
                        self.renamed.entry(own).or_default().push(DEFAULT.to_string());
                    }
                }
                K::NAMESPACE_IMPORT => namespaces.extend(named("name").map(|(name, _)| name)),
                K::PROPERTY_ACCESS_EXPRESSION if !is_closing(&table, node) => {
                    let root = table.child(node, "expression").filter(|root| table.kind(*root) == K::IDENTIFIER);
                    if root.is_some_and(|root| namespaces.contains(&text(&table, root)))
                        && let Some((name, _)) = named("name")
                    {
                        self.members.entry(name).or_default().push(Place { path: path.clone(), node });
                    }
                }
                _ => {}
            }
            if let Some(specifier) = loaded_module(&table, node) {
                self.open(analysis, &table.handle(specifier, &path))?;
            }
        }
        Ok(())
    }

    fn open(&mut self, analysis: &mut Analysis, specifier: &str) -> Result<(), String> {
        let Some(module) = analysis.session.symbol_at(specifier)? else { return Ok(()) };
        for symbol in analysis.session.exports_of(&module)?.iter() {
            let resolved = analysis.session.resolved(Some(symbol.clone()))?;
            self.opened.extend(resolved.iter().flat_map(|symbol| symbol.declarations.clone()));
        }
        Ok(())
    }

    /// The names that other files may import `name` by.
    fn names_of(&self, mut names: Vec<String>) -> Vec<String> {
        let mut at = 0;
        while at < names.len() {
            let others = self.renamed.get(&names[at]).cloned().unwrap_or_default();
            for other in others {
                if !names.contains(&other) {
                    names.push(other);
                }
            }
            at += 1;
        }
        names
    }

    /// The uses of the function, class or variable that `declaration` declares by the name at `name`; none when it
    /// is part of a module that is loaded as a whole.
    pub fn uses_of(
        &self,
        analysis: &mut Analysis,
        declaration: &Place,
        name: Option<u32>,
    ) -> Result<Option<Vec<Place>>, String> {
        let table = analysis.table(&declaration.path)?;
        let handle = table.handle(declaration.node, &declaration.path);
        if self.opened.contains(&handle) {
            return Ok(None);
        }
        let own = name.map(|name| text(&table, name));
        let default = table.kind(declaration.node) == K::EXPORT_ASSIGNMENT
            || table.has_modifier(declaration.node, K::DEFAULT_KEYWORD);
        let exported = self.names_of(own.iter().cloned().chain(default.then(|| DEFAULT.to_string())).collect());
        let mut found = Vec::new();
        if let Some(own) = &own {
            found.extend(local_uses(analysis, &declaration.path, own, &handle)?);
        }
        for local in exported.iter().flat_map(|name| self.imported.get(name)).flatten() {
            let table = analysis.table(&local.path)?;
            if stands_for(analysis, local, &handle)? {
                found.extend(named_in(&table, &text(&table, local.node)).map(|node| local.at(node)));
            }
        }
        for member in exported.iter().flat_map(|name| self.members.get(name)).flatten() {
            if stands_for(analysis, member, &handle)? {
                found.push(member.clone());
            }
        }
        Ok(Some(found))
    }
}

fn stands_for(analysis: &mut Analysis, place: &Place, declaration: &str) -> Result<bool, String> {
    let table = analysis.table(&place.path)?;
    let symbol = referenced_symbol(analysis, &place.path, &table, place.node)?;
    Ok(symbol.is_some_and(|symbol| symbol.declarations.iter().any(|known| known == declaration)))
}

/// The identifiers of a file with this name that stand for a value, and not for its declaration.
pub fn named_in<'t>(table: &'t NodeTable, name: &str) -> impl Iterator<Item = u32> + 't {
    let name = name.to_string();
    walked(table).into_iter().filter(move |node| {
        table.kind(*node) == K::IDENTIFIER
            && text(table, *node) == name
            && !is_member_name(table, *node)
            && table.parent(*node).is_none_or(|parent| {
                table.kind(parent) == K::SHORTHAND_PROPERTY_ASSIGNMENT || table.child(parent, "name") != Some(*node)
            })
    })
}

fn local_uses(analysis: &mut Analysis, path: &str, name: &str, declaration: &str) -> Result<Vec<Place>, String> {
    let table = analysis.table(path)?;
    let named: Vec<u32> = named_in(&table, name).collect();
    symbols_ahead(analysis, path, &table, &named);
    let mut found = Vec::new();
    for node in named {
        let place = Place { path: path.into(), node };
        if stands_for(analysis, &place, declaration)? {
            found.push(place);
        }
    }
    Ok(found)
}
