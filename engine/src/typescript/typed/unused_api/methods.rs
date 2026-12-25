//! Where the elements that class methods give back end up: at every place of the project that calls the method, on the
//! class itself or on a base class that declares it.
use super::Analysis;
use super::imports::symbols_ahead;
use super::outside::production_files;
use super::placement::{Placement, Spot, Start, placements_from};
use super::references::walked;
use super::resolve::referenced_symbol;
use super::sites::tags_around;
use super::syntax::{callee_name, text};
use super::uses::Uses;
use crate::typescript::types::nodes::{NodeTable, parse_handle};
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};

/// Base classes of a library that call no method of their own.
const PLAIN_BASES: [&str; 2] = ["Component", "PureComponent"];

/// A node of a file.
type Node = (String, u32);
/// A place where code calls the method.
#[derive(Clone)]
pub struct Call {
    pub path: String,
    /// The tags around the place.
    pub around: Vec<String>,
    pub spot: Spot,
}

#[derive(Default)]
pub struct Methods {
    places: HashMap<Node, Vec<Call>>,
}

/// The classes a class extends, and whether one of them is not part of the project.
struct Bases {
    classes: Vec<Node>,
    is_open: bool,
}

fn name_of(analysis: &mut Analysis, (path, member): &Node) -> Result<Option<String>, String> {
    let table = analysis.table(path)?;
    let name = table
        .child(*member, "name")
        .filter(|name| table.kind(*name) == K::IDENTIFIER);
    Ok(name.map(|name| text(&table, name)))
}

/// The class that `class` extends, as written.
fn base_of(table: &NodeTable, class: u32) -> Option<u32> {
    let clauses = table.listed(class, "heritageClauses").into_iter();
    let extended = clauses.filter(|clause| table.node_text(*clause).starts_with("extends"));
    let first = extended.flat_map(|clause| table.listed(clause, "types")).next()?;
    table.child(first, "expression")
}

fn bases_of(analysis: &mut Analysis, class: &Node) -> Result<Bases, String> {
    let mut found = Bases {
        classes: vec![class.clone()],
        is_open: false,
    };
    let mut at = class.clone();
    loop {
        let table = analysis.table(&at.0)?;
        let Some(base) = base_of(&table, at.1) else {
            return Ok(found);
        };
        let symbol = match table.kind(base) {
            K::IDENTIFIER | K::PROPERTY_ACCESS_EXPRESSION => referenced_symbol(analysis, &at.0, &table, base)?,
            _ => None,
        };
        let declaration = symbol.and_then(|symbol| symbol.value_declaration.clone());
        let place = declaration
            .as_deref()
            .and_then(parse_handle)
            .map(|(node, kind, path)| (path.to_string(), node, kind));
        match place {
            Some((path, node, K::CLASS_DECLARATION)) if analysis.input.files.contains_key(&path) => {
                if found.classes.contains(&(path.clone(), node)) {
                    return Ok(found);
                }
                at = (path, node);
                found.classes.push(at.clone());
            }
            _ => {
                found.is_open = !callee_name(&table, base).is_some_and(|name| PLAIN_BASES.contains(&name.as_str()));
                return Ok(found);
            }
        }
    }
}

/// The member of a base class that `super.name` stands for.
pub fn inherited_member(analysis: &mut Analysis, path: &str, access: u32) -> Result<Option<Node>, String> {
    let table = analysis.table(path)?;
    let outer = std::iter::successors(table.parent(access), |node| table.parent(*node));
    let class = outer
        .into_iter()
        .find(|node| matches!(table.kind(*node), K::CLASS_DECLARATION | K::CLASS_EXPRESSION));
    let (Some(class), Some(name)) = (class, callee_name(&table, access)) else {
        return Ok(None);
    };
    let bases = bases_of(analysis, &(path.to_string(), class))?;
    for (path, class) in bases.classes.into_iter().skip(1) {
        let table = analysis.table(&path)?;
        let is_named = |member: &u32| {
            table
                .child(*member, "name")
                .is_some_and(|found| text(&table, found) == name)
        };
        if let Some(member) = table.listed(class, "members").into_iter().find(is_named) {
            return Ok(Some((path, member)));
        }
    }
    Ok(None)
}

impl Methods {
    /// Finds the places of these methods, and of the methods that hand their elements on.
    pub fn of_project(analysis: &mut Analysis, methods: HashSet<Node>) -> Result<Methods, String> {
        let mut found = Methods::default();
        let mut pending: Vec<Node> = methods.into_iter().collect();
        pending.sort();
        let mut next: HashMap<Node, Vec<Node>> = HashMap::new();
        while !pending.is_empty() {
            let accesses = accesses_of(analysis, &pending)?;
            let mut later = Vec::new();
            for method in pending {
                let given = found.follow(analysis, &method, &accesses)?;
                later.extend(
                    given
                        .iter()
                        .filter(|given| !next.contains_key(*given) && **given != method)
                        .cloned(),
                );
                next.insert(method, given);
            }
            later.sort();
            later.dedup();
            pending = later;
        }
        found.join(&next);
        Ok(found)
    }

    pub fn of(&self, method: &Node) -> &[Call] {
        self.places.get(method).map(Vec::as_slice).unwrap_or_default()
    }

    /// Notes the places where the method is called, and gives the methods that give its element back in turn.
    fn follow(
        &mut self,
        analysis: &mut Analysis,
        method: &Node,
        accesses: &HashMap<String, Vec<Node>>,
    ) -> Result<Vec<Node>, String> {
        let name = name_of(analysis, method)?;
        let table = analysis.table(&method.0)?;
        let is_function = table.kind(method.1) != K::GET_ACCESSOR;
        let class = table.parent(method.1).map(|class| (method.0.clone(), class));
        let bases = match class {
            Some(class) => bases_of(analysis, &class)?,
            None => Bases {
                classes: Vec::new(),
                is_open: true,
            },
        };
        let mut places: Vec<Call> = Vec::new();
        let mut given = Vec::new();
        let found = name
            .and_then(|name| accesses.get(&name))
            .map(Vec::as_slice)
            .unwrap_or_default();
        for in_file in found.chunk_by(|one, other| one.0 == other.0) {
            let path = &in_file[0].0;
            let table = analysis.table(path)?;
            let named: Vec<u32> = in_file
                .iter()
                .filter_map(|(_, access)| table.child(*access, "name"))
                .collect();
            symbols_ahead(analysis, path, &table, &named);
            let nodes = walked(&table);
            let uses = Uses::new(&table, &nodes);
            for (_, access) in in_file {
                if !may_call(analysis, path, *access, method, &bases)? {
                    continue;
                }
                let spots = match table.kind(*access) {
                    K::BINDING_ELEMENT => {
                        vec![Spot {
                            node: *access,
                            placement: Placement::Returned,
                            by_function: is_function,
                        }]
                    }
                    _ => placements_from(
                        &uses,
                        Start {
                            node: *access,
                            is_function,
                            is_held: true,
                        },
                    ),
                };
                for spot in spots {
                    let around = tags_around(&table, spot.node, *access);
                    match spot.placement {
                        Placement::Method(method) => given.push((path.clone(), method)),
                        _ => places.push(Call {
                            path: path.clone(),
                            around,
                            spot,
                        }),
                    }
                }
            }
        }
        if bases.is_open || (places.is_empty() && given.is_empty()) {
            let spot = Spot {
                node: method.1,
                placement: Placement::Returned,
                by_function: is_function,
            };
            places.push(Call {
                path: method.0.clone(),
                around: Vec::new(),
                spot,
            });
        }
        self.places.insert(method.clone(), places);
        Ok(given)
    }

    /// Adds to each method the places of the methods that give its element back.
    fn join(&mut self, next: &HashMap<Node, Vec<Node>>) {
        let own = std::mem::take(&mut self.places);
        for method in own.keys() {
            let (mut seen, mut pending) = (HashSet::from([method]), vec![method]);
            let mut places = Vec::new();
            while let Some(at) = pending.pop() {
                places.extend(own[at].iter().cloned());
                pending.extend(next[at].iter().filter(|given| seen.insert(*given)));
            }
            self.places.insert(method.clone(), places);
        }
    }
}

/// The name of the member that `const { name } = this` takes.
fn name_taken_from_this(table: &NodeTable, element: u32) -> Option<String> {
    let declaration = table.parent(element).and_then(|pattern| table.parent(pattern))?;
    let object = table
        .child(declaration, "initializer")
        .filter(|_| table.kind(declaration) == K::VARIABLE_DECLARATION)?;
    let name = table
        .child(element, "propertyName")
        .or_else(|| table.child(element, "name"))?;
    (table.kind(object) == K::THIS_KEYWORD).then(|| text(table, name))
}

/// Every `value.name` of the project for the names of these methods, and every `const { name } = this`.
fn accesses_of(analysis: &mut Analysis, methods: &[Node]) -> Result<HashMap<String, Vec<Node>>, String> {
    let mut found: HashMap<String, Vec<Node>> = HashMap::new();
    for method in methods {
        if let Some(name) = name_of(analysis, method)? {
            found.entry(name).or_default();
        }
    }
    for path in production_files(analysis) {
        let table = analysis.table(&path)?;
        for node in walked(&table) {
            let name = match table.kind(node) {
                K::PROPERTY_ACCESS_EXPRESSION => callee_name(&table, node),
                K::BINDING_ELEMENT => name_taken_from_this(&table, node),
                _ => None,
            };
            if let Some(places) = name.and_then(|name| found.get_mut(&name)) {
                places.push((path.clone(), node));
            }
        }
    }
    Ok(found)
}

/// Whether an access may stand for the method, judged by the declaration the compiler finds for it.
fn may_call(analysis: &mut Analysis, path: &str, access: u32, method: &Node, bases: &Bases) -> Result<bool, String> {
    let table = analysis.table(path)?;
    if table.kind(access) == K::BINDING_ELEMENT {
        return Ok(true);
    }
    let is_super = table
        .child(access, "expression")
        .is_some_and(|object| table.kind(object) == K::SUPER_KEYWORD);
    let symbol = referenced_symbol(analysis, path, &table, access)?;
    let Some(declarations) = symbol
        .map(|symbol| symbol.declarations.clone())
        .filter(|found| !found.is_empty())
    else {
        let inherited = if is_super {
            inherited_member(analysis, path, access)?
        } else {
            None
        };
        return Ok(inherited.is_none_or(|inherited| inherited == *method));
    };
    for (node, _, path) in declarations.iter().filter_map(|declaration| parse_handle(declaration)) {
        if (path, node) == (method.0.as_str(), method.1) {
            return Ok(true);
        }
        let table = analysis.table(path)?;
        let owner = table.parent(node).map(|owner| (path.to_string(), owner));
        let is_type = owner
            .as_ref()
            .is_some_and(|(_, owner)| matches!(table.kind(*owner), K::INTERFACE_DECLARATION | K::TYPE_LITERAL));
        if !is_super && (is_type || owner.is_some_and(|owner| bases.classes.contains(&owner))) {
            return Ok(true);
        }
    }
    Ok(false)
}
