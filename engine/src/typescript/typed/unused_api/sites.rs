//! Where elements of a component are written: a parent that reads the props of its children may read a prop that the
//! component itself does not.
use super::placement::{Placement, is_component_name, placements_of};
use super::reads::Reads;
use super::syntax::{callee_name, is_wrapper_call, text, unwrap_expression};
use super::uses::Uses;
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Parents that hand their children on and read nothing from them.
const TRANSPARENT: [&str; 5] = ["Fragment", "Profiler", "Provider", "StrictMode", "Suspense"];

struct Site {
    /// The elements around this one, the nearest first, by the last part of their tag.
    around: Vec<String>,
    placement: Placement,
    /// The props whose value is written as a literal or as a constant (`EXIT_DELAY`), as a marker for a parent is.
    fixed: Rc<HashSet<String>>,
}

/// The code that reads the props of an element it is given.
#[derive(Default)]
pub struct Elements {
    named: Reads,
    /// Components that hand on all props of an element, or read them by a name worked out at run time.
    readers: HashSet<String>,
    /// Other code does so, and any component of the project may call it.
    unknown_reader: bool,
    sites: HashMap<usize, Vec<Site>>,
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
fn tags_around(table: &NodeTable, node: u32, element: u32) -> Vec<String> {
    let outer = std::iter::successors(table.parent(node), |node| table.parent(*node));
    let tags = outer.filter_map(|outer| match table.kind(outer) {
        K::JSX_ELEMENT => table.child(outer, "openingElement"),
        K::JSX_SELF_CLOSING_ELEMENT | K::JSX_OPENING_ELEMENT => Some(outer),
        _ => None,
    });
    tags.filter(|opening| *opening != element)
        .filter_map(|opening| table.child(opening, "tagName"))
        .filter_map(|name| callee_name(table, name))
        .collect()
}

/// The components whose code `node` is part of.
fn components_around(table: &NodeTable, node: u32) -> Vec<String> {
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
        .map(|name| text(table, name))
        .filter(|name| is_component_name(name))
        .collect()
}

impl Elements {
    /// What the code at `node` reads of an element it is given.
    pub fn note(&mut self, table: &NodeTable, node: u32, reads: Reads) {
        if reads.reads_all() {
            let readers = components_around(table, node);
            self.unknown_reader |= readers.is_empty();
            self.readers.extend(readers);
        }
        self.named.include(reads);
    }

    pub fn place(&mut self, target: usize, uses: &Uses, element: u32) {
        let fixed = Rc::new(fixed_of(uses.table, element));
        let sites = placements_of(uses, element).into_iter().map(|(node, placement)| Site {
            around: tags_around(uses.table, node, element),
            placement,
            fixed: fixed.clone(),
        });
        self.sites.entry(target).or_default().extend(sites);
    }

    /// An element made by a call, which any parent may be given.
    pub fn place_made(&mut self, target: usize) {
        self.sites.entry(target).or_default().push(Site {
            around: Vec::new(),
            placement: Placement::Held,
            fixed: Rc::default(),
        });
    }

    /// Whether code around the component `target` may read its prop. `known` are the components of the project.
    pub fn may_read(&self, target: usize, prop: &str, known: &HashSet<String>) -> bool {
        let reads_all = self.unknown_reader || !self.readers.is_empty();
        let sites = self.sites.get(&target).map(Vec::as_slice).unwrap_or_default();
        self.named.names(prop)
            || sites.iter().any(|site| {
                let parent = site.around.iter().find(|tag| !TRANSPARENT.contains(&tag.as_str()));
                let by_library = site.placement == Placement::Held
                    || parent.is_some_and(|tag| {
                        is_component_name(tag) && (site.placement == Placement::Passed || !known.contains(tag))
                    });
                (matches!(site.placement, Placement::Returned | Placement::Held) && reads_all)
                    || (by_library && site.fixed.contains(prop))
                    || site
                        .around
                        .iter()
                        .any(|tag| self.readers.contains(tag) || (self.unknown_reader && known.contains(tag)))
            })
    }
}
