//! Every place in production code that uses a function or class, whatever name a file imports it by.
use crate::typescript::typed::unused_api::Analysis;
use crate::typescript::typed::unused_api::imports::symbols_ahead;
use crate::typescript::typed::unused_api::origins::clones::Clone;
use crate::typescript::typed::unused_api::outside::production_files;
use crate::typescript::typed::unused_api::reads::is_member_name;
use crate::typescript::typed::unused_api::references::walked;
use crate::typescript::typed::unused_api::resolve::referenced_symbol;
use crate::typescript::typed::unused_api::syntax::{callee_name, text};
use crate::typescript::types::nodes::{NodeTable, ROOT, parse_handle};
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

mod uses;
pub(super) use uses::{Use, holder_of};

const DEFAULT: &str = "default";

/// A node of a file.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Place {
    pub path: Rc<str>,
    pub node: u32,
}

impl Place {
    pub fn at(&self, node: u32) -> Place {
        Place {
            path: self.path.clone(),
            node,
        }
    }

    pub fn of_handle(handle: &str) -> Option<Place> {
        parse_handle(handle).map(|(node, _, path)| Place {
            path: path.into(),
            node,
        })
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
    /// `cloneElement(...)` calls that give more props or children.
    pub(super) clones: Vec<Clone>,
    /// The identifiers that stand for a value, by file and name.
    known: HashMap<Rc<str>, HashMap<String, Vec<u32>>>,
    uses: HashMap<Place, Option<Rc<Vec<Use>>>>,
}

/// The specifier of a module that `node` loads as a whole.
fn loaded_module(table: &NodeTable, node: u32) -> Option<u32> {
    match table.kind(node) {
        K::NAMESPACE_EXPORT => table
            .parent(node)
            .and_then(|export| table.child(export, "moduleSpecifier")),
        K::EXTERNAL_MODULE_REFERENCE => table.child(node, "expression"),
        K::CALL_EXPRESSION => {
            let callee = table.child(node, "expression")?;
            let loads = table.kind(callee) == K::IMPORT_KEYWORD
                || (table.kind(callee) == K::IDENTIFIER && text(table, callee) == "require");
            loads
                .then(|| table.listed(node, "arguments").first().copied())
                .flatten()
        }
        _ => None,
    }
}

/// Whether a call gives an element more props or other children.
fn is_clone(table: &NodeTable, node: u32) -> bool {
    table.kind(node) == K::CALL_EXPRESSION
        && table
            .child(node, "expression")
            .and_then(|callee| callee_name(table, callee))
            .as_deref()
            == Some("cloneElement")
        && table.listed(node, "arguments").len() > 1
}

/// Whether a namespace is used as an object, and not only for one of its members.
fn is_handed_on(table: &NodeTable, namespace: u32) -> bool {
    table.parent(namespace).is_some_and(|parent| {
        !matches!(
            table.kind(parent),
            K::PROPERTY_ACCESS_EXPRESSION | K::QUALIFIED_NAME | K::TYPE_QUERY
        )
    })
}

fn is_closing(table: &NodeTable, name: u32) -> bool {
    table
        .parent(name)
        .is_some_and(|parent| table.kind(parent) == K::JSX_CLOSING_ELEMENT)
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
        let mut namespaces = HashMap::new();
        for node in (ROOT..table.count()).filter(|node| !table.is_reparsed(*node)) {
            let named = |property: &str| table.child(node, property).map(|name| (text(&table, name), name));
            match table.kind(node) {
                K::IMPORT_CLAUSE => {
                    let local = table.child(node, "name");
                    let places = self.imported.entry(DEFAULT.to_string()).or_default();
                    places.extend(local.map(|node| Place {
                        path: path.clone(),
                        node,
                    }));
                }
                K::IMPORT_SPECIFIER => {
                    let (Some(local), Some((name, _))) = (
                        table.child(node, "name"),
                        named("propertyName").or_else(|| named("name")),
                    ) else {
                        continue;
                    };
                    self.imported.entry(name).or_default().push(Place {
                        path: path.clone(),
                        node: local,
                    });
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
                K::NAMESPACE_IMPORT => {
                    let clause = table.parent(node).and_then(|clause| table.parent(clause));
                    let specifier = clause.and_then(|import| table.child(import, "moduleSpecifier"));
                    namespaces.extend(named("name").map(|(name, _)| name).zip(specifier));
                }
                K::PROPERTY_ACCESS_EXPRESSION if !is_closing(&table, node) => {
                    let root = table
                        .child(node, "expression")
                        .filter(|root| table.kind(*root) == K::IDENTIFIER);
                    if root.is_some_and(|root| namespaces.contains_key(&text(&table, root)))
                        && let Some((name, _)) = named("name")
                    {
                        self.members.entry(name).or_default().push(Place {
                            path: path.clone(),
                            node,
                        });
                    }
                }
                _ => {}
            }
            if is_clone(&table, node) {
                self.clones.push(Clone::new(Place {
                    path: path.clone(),
                    node,
                }));
            }
            if let Some(specifier) = loaded_module(&table, node) {
                self.open(analysis, &table.handle(specifier, &path))?;
            }
        }
        for (name, specifier) in namespaces {
            if self
                .named_in(&table, &path, &name)
                .iter()
                .any(|node| is_handed_on(&table, *node))
            {
                self.open(analysis, &table.handle(specifier, &path))?;
            }
        }
        Ok(())
    }

    fn open(&mut self, analysis: &mut Analysis, specifier: &str) -> Result<(), String> {
        let Some(module) = analysis.session.symbol_at(specifier)? else {
            return Ok(());
        };
        for symbol in analysis.session.exports_of(&module)?.iter() {
            let resolved = analysis.session.resolved(Some(symbol.clone()))?;
            self.opened
                .extend(resolved.iter().flat_map(|symbol| symbol.declarations.clone()));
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
    pub fn places_of(
        &mut self,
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
        let exported = self.names_of(
            own.iter()
                .cloned()
                .chain(default.then(|| DEFAULT.to_string()))
                .collect(),
        );
        let mut found = Vec::new();
        if let Some(own) = &own {
            found.extend(self.local_uses(analysis, &declaration.path, own, &handle)?);
        }
        let imported: Vec<Place> = exported
            .iter()
            .flat_map(|name| self.imported.get(name))
            .flatten()
            .cloned()
            .collect();
        for local in imported {
            let table = analysis.table(&local.path)?;
            if stands_for(analysis, &local, &handle)? {
                let named = self.named_in(&table, &local.path, &text(&table, local.node));
                found.extend(named.iter().map(|node| local.at(*node)));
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

impl Names {
    /// The identifiers of a file with this name that stand for a value, and not for its declaration.
    pub fn named_in(&mut self, table: &NodeTable, path: &Rc<str>, name: &str) -> &[u32] {
        let known = self.known.entry(path.clone()).or_insert_with(|| values_by_name(table));
        known.get(name).map(Vec::as_slice).unwrap_or_default()
    }

    fn local_uses(
        &mut self,
        analysis: &mut Analysis,
        path: &Rc<str>,
        name: &str,
        declaration: &str,
    ) -> Result<Vec<Place>, String> {
        let table = analysis.table(path)?;
        let named = self.named_in(&table, path, name);
        symbols_ahead(analysis, path, &table, named);
        let mut found = Vec::new();
        for node in named {
            let place = Place {
                path: path.clone(),
                node: *node,
            };
            if stands_for(analysis, &place, declaration)? {
                found.push(place);
            }
        }
        Ok(found)
    }
}

fn stands_for(analysis: &mut Analysis, place: &Place, declaration: &str) -> Result<bool, String> {
    let table = analysis.table(&place.path)?;
    let symbol = referenced_symbol(analysis, &place.path, &table, place.node)?;
    Ok(symbol.is_some_and(|symbol| symbol.declarations.iter().any(|known| known == declaration)))
}

fn values_by_name(table: &NodeTable) -> HashMap<String, Vec<u32>> {
    let mut found: HashMap<String, Vec<u32>> = HashMap::new();
    for node in walked(table) {
        let is_value = table.kind(node) == K::IDENTIFIER
            && !is_member_name(table, node)
            && table.parent(node).is_none_or(|parent| {
                table.kind(parent) == K::SHORTHAND_PROPERTY_ASSIGNMENT || table.child(parent, "name") != Some(node)
            });
        if is_value {
            found.entry(text(table, node)).or_default().push(node);
        }
    }
    found
}
