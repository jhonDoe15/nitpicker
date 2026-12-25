//! Where elements of a component are written: a parent that reads the props of its children may read a prop that the
//! component itself does not.
use super::placement::{Placement, Spot, is_component_name, placements_of};
use super::reads::Reads;
use super::syntax::{callee_name, is_wrapper_call, text, unwrap_expression};
use super::uses::Uses;
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Parents that hand their children on and read nothing from them.
const TRANSPARENT: [&str; 5] = ["Fragment", "Profiler", "Provider", "StrictMode", "Suspense"];

pub struct Site {
    pub path: Rc<str>,
    pub node: u32,
    /// The elements around this one, the nearest first, by the last part of their tag.
    around: Vec<String>,
    pub placement: Placement,
    /// The props whose value is written as a literal or as a constant (`EXIT_DELAY`), as a marker for a parent is.
    pub fixed: Rc<HashSet<String>>,
}

impl Site {
    /// The nearest element around this one that may read its props.
    pub fn parent(&self) -> Option<&String> {
        self.around.iter().find(|tag| !TRANSPARENT.contains(&tag.as_str()))
    }

    /// Markers are read from an element that is given away, not from what a function gives back when it is called.
    pub fn new(path: &str, around: Vec<String>, spot: &Spot, fixed: &Rc<HashSet<String>>) -> Site {
        let fixed = if spot.by_function { Rc::default() } else { fixed.clone() };
        Site {
            path: path.into(),
            node: spot.node,
            around,
            placement: spot.placement,
            fixed,
        }
    }
}

/// Code that reads the props of elements that come from code that is not followed.
pub struct OpenRead {
    pub reads: Reads,
    /// The components it is part of.
    pub components: Vec<String>,
    /// The files that load its file, directly or through others.
    pub loaders: HashSet<String>,
    /// The components of those files, which may call it.
    pub nearby: HashSet<String>,
}

/// An element that a class method, a function of an object or an exported function gives back, by the file and the
/// declaration of that function.
#[derive(Clone)]
pub struct Given {
    pub target: usize,
    pub method: (String, u32),
    pub fixed: Rc<HashSet<String>>,
}

#[derive(Default)]
pub struct Elements {
    open: Vec<OpenRead>,
    pub given: Vec<Given>,
    /// The same for functions that other files import.
    pub exported: Vec<Given>,
    pub sites: HashMap<usize, Vec<Site>>,
}

fn is_constant_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
        && !name.contains(|found: char| found.is_ascii_lowercase())
}

fn is_fixed_value(table: &NodeTable, value: u32) -> bool {
    match table.kind(value) {
        K::IDENTIFIER => is_constant_name(&text(table, value)),
        K::PROPERTY_ACCESS_EXPRESSION => [table.child(value, "expression"), table.child(value, "name")]
            .into_iter()
            .all(|part| {
                part.is_some_and(|part| table.kind(part) == K::IDENTIFIER && is_component_name(&text(table, part)))
            }),
        K::PREFIX_UNARY_EXPRESSION => table
            .child(value, "operand")
            .is_some_and(|operand| table.kind(operand) == K::NUMERIC_LITERAL),
        kind => matches!(
            kind,
            K::STRING_LITERAL
                | K::NUMERIC_LITERAL
                | K::TRUE_KEYWORD
                | K::FALSE_KEYWORD
                | K::NO_SUBSTITUTION_TEMPLATE_LITERAL
        ),
    }
}

fn is_fixed(table: &NodeTable, attribute: u32) -> bool {
    let Some(value) = table.child(attribute, "initializer") else {
        return true;
    };
    let written = if table.kind(value) == K::JSX_EXPRESSION {
        table.child(value, "expression")
    } else {
        Some(value)
    };
    written
        .map(|written| unwrap_expression(table, written))
        .is_some_and(|written| is_fixed_value(table, written))
}

fn fixed_of(table: &NodeTable, opening: u32) -> HashSet<String> {
    let attributes = table
        .child(opening, "attributes")
        .map(|attributes| table.listed(attributes, "properties"))
        .unwrap_or_default();
    let written = attributes
        .into_iter()
        .filter(|attribute| table.kind(*attribute) == K::JSX_ATTRIBUTE && is_fixed(table, *attribute));
    written
        .filter_map(|attribute| table.child(attribute, "name"))
        .map(|name| table.node_text(name).to_string())
        .collect()
}

/// The tags of the elements around `node`, the nearest first, `element` itself left out.
pub fn tags_around(table: &NodeTable, node: u32, element: u32) -> Vec<String> {
    let names = tag_names_around(table, node, element).into_iter();
    names.filter_map(|name| callee_name(table, name)).collect()
}

/// The names of those tags, as written.
fn tag_names_around(table: &NodeTable, node: u32, element: u32) -> Vec<u32> {
    let outer = std::iter::successors(table.parent(node), |node| table.parent(*node));
    let tags = outer.filter_map(|outer| match table.kind(outer) {
        K::JSX_ELEMENT => table.child(outer, "openingElement"),
        K::JSX_SELF_CLOSING_ELEMENT | K::JSX_OPENING_ELEMENT => Some(outer),
        _ => None,
    });
    tags.filter(|opening| *opening != element)
        .filter_map(|opening| table.child(opening, "tagName"))
        .collect()
}

/// The tag name of the nearest element around `node` that may read the props of what it is given.
pub fn parent_tag(table: &NodeTable, node: u32) -> Option<u32> {
    let is_reader = |name: &u32| callee_name(table, *name).is_some_and(|name| !TRANSPARENT.contains(&name.as_str()));
    tag_names_around(table, node, node).into_iter().find(is_reader)
}

/// The components whose code `node` is part of.
pub fn components_around(table: &NodeTable, node: u32) -> Vec<String> {
    let outer = std::iter::successors(Some(node), |node| table.parent(*node));
    let names = outer.filter_map(|node| match table.kind(node) {
        K::FUNCTION_DECLARATION | K::FUNCTION_EXPRESSION | K::CLASS_DECLARATION => table.child(node, "name"),
        K::VARIABLE_DECLARATION => table.child(node, "name").filter(|_| {
            let value = table
                .child(node, "initializer")
                .map(|value| unwrap_expression(table, value));
            value.is_some_and(|value| {
                is_wrapper_call(table, value) || matches!(table.kind(value), K::ARROW_FUNCTION | K::FUNCTION_EXPRESSION)
            })
        }),
        _ => None,
    });
    names
        .filter(|name| table.kind(*name) == K::IDENTIFIER)
        .map(|name| text(table, name).trim_start_matches('_').to_string())
        .filter(|name| is_component_name(name))
        .collect()
}

impl OpenRead {
    /// Whether it may be given an element at this place.
    fn may_get(&self, site: &Site, known: &HashSet<String>) -> bool {
        let by_name = !self.reads.reads_all();
        (site.placement == Placement::Tested && self.loaders.contains(&*site.path))
            || matches!(
                site.placement,
                Placement::Returned | Placement::Exported(_) | Placement::Member(_) | Placement::Held
            )
            || site.around.iter().any(|tag| {
                self.components.contains(tag)
                    || ((by_name || self.components.is_empty()) && self.nearby.contains(tag))
                    || (by_name && is_component_name(tag) && !known.contains(tag))
            })
    }
}

impl Elements {
    pub fn note(&mut self, read: OpenRead) {
        self.open.push(read);
    }

    pub fn place(&mut self, target: usize, path: &str, uses: &Uses, element: u32) {
        let fixed = Rc::new(fixed_of(uses.table, element));
        for spot in placements_of(uses, element) {
            let given = |method| Given {
                target,
                method: (path.to_string(), method),
                fixed: fixed.clone(),
            };
            match spot.placement {
                Placement::Method(method) => {
                    self.given.push(given(method));
                    continue;
                }
                Placement::Member(member) if !fixed.is_empty() => self.given.push(given(member)),
                Placement::Exported(function) if !fixed.is_empty() => self.exported.push(given(function)),
                _ => {}
            }
            let around = tags_around(uses.table, spot.node, element);
            self.sites
                .entry(target)
                .or_default()
                .push(Site::new(path, around, &spot, &fixed));
        }
    }

    /// An element made by a call, which any parent may be given.
    pub fn place_made(&mut self, target: usize) {
        self.sites.entry(target).or_default().push(Site {
            path: "".into(),
            node: ROOT,
            around: Vec::new(),
            placement: Placement::Held,
            fixed: Rc::default(),
        });
    }

    /// Whether code around the component `target` may read its prop. `known` are the components of the project.
    pub fn may_read(&self, target: usize, prop: &str, known: &HashSet<String>) -> bool {
        let sites = self.sites.get(&target).map(Vec::as_slice).unwrap_or_default();
        sites.iter().any(|site| {
            let by_library = site.placement == Placement::Held
                || site.parent().is_some_and(|tag| {
                    is_component_name(tag) && (site.placement == Placement::Passed || !known.contains(tag))
                });
            (by_library && site.fixed.contains(prop))
                || self
                    .open
                    .iter()
                    .any(|read| read.reads.may_read(prop) && read.may_get(site, known))
        })
    }
}
