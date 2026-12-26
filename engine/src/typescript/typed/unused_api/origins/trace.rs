//! Follows a value inwards to the elements it can be, all sources at once.
use super::names::{Names, Place};
use super::values::{Value, returned_by};
use crate::typescript::typed::unused_api::Analysis;
use crate::typescript::typed::unused_api::element_types::may_hold_element;
use crate::typescript::typed::unused_api::methods::inherited_member;
use crate::typescript::typed::unused_api::resolve::referenced_symbol;
use crate::typescript::typed::unused_api::syntax::unwrap_expression;
use crate::typescript::typed::unused_api::uses::is_function;
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;

/// How many values are looked at for one reader.
const FOLLOWED: usize = 2_000;
/// How many names inside each other are told apart; what is found further in counts as anything below.
pub(super) const DEEPEST: usize = 6;
/// Stands for every entry of a list and every property of an object.
pub(super) const ANY: &str = "*";
/// Stands for the value itself and everything inside it, elements inside elements too.
pub(super) const BELOW: &str = "**";
pub(super) const PROPS: &str = "props";

/// What is found in a value by these names, one inside the other: `props`, `icon` for the icon of an element.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Item {
    pub place: Place,
    pub names: Vec<String>,
    /// Whether the types say that nothing is there, so that a source that is not followed does not count.
    pub is_unlikely: bool,
}

impl Item {
    pub fn new(place: Place, names: &[String]) -> Item {
        let mut names = names.to_vec();
        if let Some(end) = names.iter().position(|name| name == BELOW) {
            names.truncate(end + 1);
        }
        if names.len() > DEEPEST {
            names = vec![BELOW.to_string()];
        }
        Item {
            place,
            names,
            is_unlikely: false,
        }
    }
}

/// An answer that is none when the source is code that is not followed.
pub(super) type Followed<T> = Result<Option<T>, String>;

/// What a value can be.
#[derive(Default)]
pub struct Sources {
    /// The opening tags of the elements that are known.
    pub elements: Vec<Place>,
    /// Whether other values may come from code that is not followed.
    pub is_open: bool,
}

pub struct Trace<'a, 'b> {
    pub(super) analysis: &'a mut Analysis<'b>,
    pub(super) names: &'a mut Names,
    found: Sources,
}

pub(super) fn before(name: &str, names: &[String]) -> Vec<String> {
    std::iter::once(name.to_string()).chain(names.iter().cloned()).collect()
}

impl<'a, 'b> Trace<'a, 'b> {
    pub fn new(analysis: &'a mut Analysis<'b>, names: &'a mut Names) -> Trace<'a, 'b> {
        Trace {
            analysis,
            names,
            found: Sources::default(),
        }
    }

    /// What `place`, an expression or a pattern, can be.
    pub fn sources_of(mut self, place: Place) -> Result<Sources, String> {
        let table = self.analysis.table(&place.path)?;
        let mut seen = HashSet::new();
        // Each item with the one that led to it.
        let mut steps: Vec<(Item, Option<usize>)> = Vec::new();
        let mut pending = Vec::new();
        if table.kind(place.node) == K::OBJECT_BINDING_PATTERN {
            match self.taken_apart(&place, &[])? {
                Some(first) => pending = first,
                None => self.found.is_open = true,
            }
        } else {
            pending.push(Item::new(place, &[]));
        }
        let mut pending: Vec<(Item, Option<usize>)> = pending.into_iter().map(|item| (item, None)).collect();
        while let Some((item, from)) = pending.pop() {
            if !seen.insert(item.clone()) {
                continue;
            }
            let at = steps.len();
            steps.push((item.clone(), from));
            if seen.len() > FOLLOWED {
                self.found.is_open = true;
                break;
            }
            match self.step(&item)? {
                Some(next) => pending.extend(next.into_iter().map(|mut next| {
                    next.is_unlikely |= item.is_unlikely;
                    (next, Some(at))
                })),
                None if item.is_unlikely || self.found.is_open => {}
                None => self.found.is_open = self.may_lead_to_element(&steps)?,
            }
        }
        Ok(self.found)
    }

    /// Whether the types of all values on the way from the reader to the last step let an element through.
    fn may_lead_to_element(&mut self, steps: &[(Item, Option<usize>)]) -> Result<bool, String> {
        let mut at = steps.len().checked_sub(1);
        while let Some(index) = at {
            let (item, from) = &steps[index];
            if !may_hold_element(self.analysis, &item.place.path, item.place.node, &item.names)? {
                return Ok(false);
            }
            at = *from;
        }
        Ok(true)
    }

    fn step(&mut self, item: &Item) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&item.place.path)?;
        let place = item.place.at(unwrap_expression(&table, item.place.node));
        let names = item.names.as_slice();
        let (first, inner) = names
            .split_first()
            .map_or(("", names), |(first, inner)| (first.as_str(), inner));
        let all = |nodes: Vec<u32>, names: &[String]| -> Vec<Item> {
            nodes.into_iter().map(|node| Item::new(place.at(node), names)).collect()
        };
        match self.names.value_of(&table, &place) {
            Value::Unknown => Ok(None),
            Value::Nothing => Ok(Some(Vec::new())),
            Value::Element(tag) => self.of_element(&place, tag, first, inner),
            Value::Fragment(children) => Ok(Some(match (first, inner.first().map(String::as_str)) {
                (ANY, _) => vec![Item::new(place, inner)],
                (BELOW, _) | (PROPS, Some(BELOW)) => all(children, &[BELOW.to_string()]),
                (PROPS, Some("children")) => all(children, &inner[1..]),
                _ => Vec::new(),
            })),
            Value::Cloned {
                element,
                props,
                children,
            } => {
                let mut found = match first {
                    ANY => return Ok(Some(vec![Item::new(place, inner)])),
                    _ => vec![Item::new(place.at(element), names)],
                };
                let given = if first == BELOW { names } else { inner };
                if first == BELOW || (first == PROPS && !inner.is_empty()) {
                    found.extend(props.map(|props| Item::new(place.at(props), given)));
                }
                match given.first().map(String::as_str) {
                    Some(BELOW) => found.extend(all(children, given)),
                    Some("children") if first == PROPS => found.extend(all(children, &given[1..])),
                    _ => {}
                }
                Ok(Some(found))
            }
            Value::Literal => Ok(Self::of_literal(&place, &table, names)),
            Value::List(entries) => Ok(Some(all(entries, if first == ANY { inner } else { names }))),
            Value::Same(nodes) => Ok(Some(all(nodes, names))),
            Value::Spread(list) => Ok(Some(all(vec![list], &before(ANY, names)))),
            Value::Listed(function) => {
                Ok(returned_by(&table, function).map(|nodes| all(nodes, if first == ANY { inner } else { names })))
            }
            Value::Returned(function) => Ok(returned_by(&table, function).map(|nodes| all(nodes, names))),
            Value::Entry(list) => Ok(Some(vec![Item::new(place.at(list), &before(ANY, names))])),
            Value::Member(object, name) if table.kind(object) == K::THIS_KEYWORD => {
                if name == PROPS {
                    self.of_own_props(&place, names)
                } else {
                    Ok(None)
                }
            }
            Value::Member(object, name) => Ok(Some(vec![Item::new(place.at(object), &before(&name, names))])),
            Value::Called(callee) => self.called(&place.at(callee), names),
            Value::Named(name) => self.declared(&place.at(name), names),
        }
    }

    fn of_element(&mut self, place: &Place, tag: u32, first: &str, inner: &[String]) -> Followed<Vec<Item>> {
        match first {
            "" => {
                self.found.elements.push(place.at(tag));
                Ok(Some(Vec::new()))
            }
            ANY => Ok(Some(vec![Item::new(place.clone(), inner)])),
            BELOW => {
                self.found.elements.push(place.at(tag));
                self.prop_of_tag(&place.at(tag), &[BELOW.to_string()])
            }
            PROPS if !inner.is_empty() => self.prop_of_tag(&place.at(tag), inner),
            _ => Ok(Some(Vec::new())),
        }
    }

    /// The one place that declares what an identifier or a member access names.
    pub(super) fn declaration_of(&mut self, place: &Place) -> Followed<Place> {
        let table = self.analysis.table(&place.path)?;
        let symbol = referenced_symbol(self.analysis, &place.path, &table, place.node)?;
        let Some(symbol) = symbol.filter(|symbol| symbol.declarations.len() == 1) else {
            return Ok(None);
        };
        Ok(Place::of_handle(&symbol.declarations[0])
            .filter(|found| self.analysis.input.files.contains_key(&*found.path)))
    }

    fn declared(&mut self, name: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let Some(declaration) = self.declaration_of(name)? else {
            return Ok(None);
        };
        let table = self.analysis.table(&declaration.path)?;
        let first = match table.kind(declaration.node) {
            K::VARIABLE_DECLARATION => self.of_variable(&declaration, names)?,
            K::BINDING_ELEMENT => self.of_binding(&declaration, names)?,
            K::PARAMETER => self.of_parameter(&declaration, names)?,
            K::FUNCTION_DECLARATION | K::CLASS_DECLARATION | K::ENUM_DECLARATION => {
                let is_static = names.first().is_some_and(|name| name != BELOW);
                return Ok((!is_static).then(Vec::new));
            }
            _ => None,
        };
        let Some(first) = first else { return Ok(None) };
        Ok(self
            .changes_of(declaration, names)?
            .map(|later| first.into_iter().chain(later).collect()))
    }

    /// What a function of the project gives back.
    fn called(&mut self, callee: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&callee.path)?;
        let is_super = table.kind(callee.node) == K::PROPERTY_ACCESS_EXPRESSION
            && table
                .child(callee.node, "expression")
                .is_some_and(|object| table.kind(object) == K::SUPER_KEYWORD);
        if table.kind(callee.node) != K::IDENTIFIER && !is_super {
            return Ok(None);
        }
        let declaration = match self.declaration_of(callee)? {
            None if is_super => inherited_member(self.analysis, &callee.path, callee.node)?.map(|(path, node)| Place {
                path: path.into(),
                node,
            }),
            found => found,
        };
        let Some(declaration) = declaration else {
            return Ok(None);
        };
        let table = self.analysis.table(&declaration.path)?;
        Ok(function_at(&table, declaration.node)
            .and_then(|function| given_by(&table, function))
            .map(|nodes| {
                nodes
                    .into_iter()
                    .map(|node| Item::new(declaration.at(node), names))
                    .collect()
            }))
    }
}

/// The function that a declaration stands for.
pub(super) fn function_at(table: &NodeTable, declaration: u32) -> Option<u32> {
    let function = match table.kind(declaration) {
        K::VARIABLE_DECLARATION => {
            let is_fixed = table
                .parent(declaration)
                .is_some_and(|list| table.node_text(list).starts_with("const"));
            table
                .child(declaration, "initializer")
                .filter(|_| is_fixed)
                .map(|value| unwrap_expression(table, value))?
        }
        K::PROPERTY_ASSIGNMENT => {
            let value = table.child(declaration, "initializer")?;
            unwrap_expression(table, value)
        }
        _ => declaration,
    };
    is_function(table.kind(function)).then_some(function)
}

/// What a function gives back; none for one that gives back a promise or a list of steps.
fn given_by(table: &NodeTable, function: u32) -> Option<Vec<u32>> {
    let is_plain = table.child(function, "asteriskToken").is_none() && !table.has_modifier(function, K::ASYNC_KEYWORD);
    returned_by(table, function).filter(|_| is_plain)
}
