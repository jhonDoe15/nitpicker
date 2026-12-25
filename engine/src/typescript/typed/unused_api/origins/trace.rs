//! Follows a value inwards to the elements it can be.
use super::names::{Names, Place};
use super::values::{Value, returned_by, value_of, variable_values};
use crate::typescript::typed::unused_api::Analysis;
use crate::typescript::typed::unused_api::methods::inherited_member;
use crate::typescript::typed::unused_api::resolve::referenced_symbol;
use crate::typescript::typed::unused_api::syntax::{literal_key_name, unwrap_expression};
use crate::typescript::typed::unused_api::uses::is_function;
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;

/// How many expressions are looked at for one reader.
const FOLLOWED: usize = 2_000;

/// What is still to be followed.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Item {
    /// The value of an expression, or of the name in a pattern.
    Value(Place),
    /// What is found in an object by these names, one inside the other.
    Property(Place, Vec<String>),
}

/// Stands for every entry of a list and every property of an object.
pub(super) const ANY: &str = "*";
/// How many names inside each other are followed.
const DEEPEST: usize = 8;

impl Item {
    /// What the item holds by further names.
    pub(super) fn deeper(self, names: &[String]) -> Item {
        match self {
            item if names.is_empty() => item,
            Item::Value(place) => Item::Property(place, names.to_vec()),
            Item::Property(place, path) => Item::Property(place, [path.as_slice(), names].concat()),
        }
    }
}

/// An answer that is none when the source is code that is not followed.
pub(super) type Followed<T> = Result<Option<T>, String>;

pub struct Trace<'a, 'b> {
    pub(super) analysis: &'a mut Analysis<'b>,
    pub(super) names: &'a Names,
    pub(super) seen: HashSet<Item>,
}

impl<'a, 'b> Trace<'a, 'b> {
    pub fn new(analysis: &'a mut Analysis<'b>, names: &'a Names) -> Trace<'a, 'b> {
        Trace { analysis, names, seen: HashSet::new() }
    }

    /// The opening tags of the elements that `place`, an expression or a pattern, can be.
    pub fn elements_of(&mut self, place: Place) -> Followed<Vec<Place>> {
        let table = self.analysis.table(&place.path)?;
        let first = if table.kind(place.node) == K::OBJECT_BINDING_PATTERN {
            self.pattern_value(&place)?
        } else {
            Some(vec![Item::Value(place)])
        };
        let Some(mut pending) = first else { return Ok(None) };
        let mut elements = Vec::new();
        while let Some(item) = pending.pop() {
            if !self.seen.insert(item.clone()) {
                continue;
            }
            if self.seen.len() > FOLLOWED {
                return Ok(None);
            }
            let next = match item {
                Item::Value(place) => self.value(place, &mut elements)?,
                Item::Property(_, names) if names.len() > DEEPEST => None,
                Item::Property(object, names) => self.property(object, &names)?,
            };
            match next {
                Some(next) => pending.extend(next),
                None => return Ok(None),
            }
        }
        Ok(Some(elements))
    }

    fn value(&mut self, place: Place, elements: &mut Vec<Place>) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&place.path)?;
        let values = |nodes: Vec<u32>| Some(nodes.into_iter().map(|node| Item::Value(place.at(node))).collect());
        match value_of(&table, unwrap_expression(&table, place.node)) {
            Value::Nothing => Ok(Some(Vec::new())),
            Value::Element(tag) => {
                elements.push(place.at(tag));
                Ok(Some(Vec::new()))
            }
            Value::Same(nodes) => Ok(values(nodes)),
            Value::Returned(function) | Value::Listed(function) => Ok(returned_by(&table, function).and_then(values)),
            Value::Entry(list) => Ok(Some(vec![Item::Property(place.at(list), vec![ANY.to_string()])])),
            Value::Named(name) => self.declared_value(&place.at(name)),
            Value::Member(object, name) => Ok(Some(vec![Item::Property(place.at(object), vec![name])])),
            Value::Called(callee) => self.called(&place.at(callee)),
            Value::Unknown => Ok(None),
        }
    }

    /// The one place that declares what an identifier or a member access names.
    pub(super) fn declaration_of(&mut self, place: &Place) -> Followed<Place> {
        let table = self.analysis.table(&place.path)?;
        let symbol = referenced_symbol(self.analysis, &place.path, &table, place.node)?;
        let Some(symbol) = symbol.filter(|symbol| symbol.declarations.len() == 1) else { return Ok(None) };
        Ok(Place::of_handle(&symbol.declarations[0])
            .filter(|found| self.analysis.input.files.contains_key(&*found.path)))
    }

    fn declared_value(&mut self, name: &Place) -> Followed<Vec<Item>> {
        let Some(declaration) = self.declaration_of(name)? else { return Ok(None) };
        let table = self.analysis.table(&declaration.path)?;
        let node = declaration.node;
        match table.kind(node) {
            K::VARIABLE_DECLARATION => Ok(variable_values(&table, node)
                .map(|nodes| nodes.into_iter().map(|node| Item::Value(declaration.at(node))).collect())),
            K::BINDING_ELEMENT => self.element_of_pattern(&declaration),
            K::PARAMETER => self.parameter(&declaration),
            K::FUNCTION_DECLARATION | K::CLASS_DECLARATION | K::ENUM_DECLARATION => Ok(Some(Vec::new())),
            _ => Ok(None),
        }
    }

    /// What a function of the project gives back.
    pub(super) fn called(&mut self, callee: &Place) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&callee.path)?;
        let is_super = table.kind(callee.node) == K::PROPERTY_ACCESS_EXPRESSION
            && table.child(callee.node, "expression").is_some_and(|object| table.kind(object) == K::SUPER_KEYWORD);
        if table.kind(callee.node) != K::IDENTIFIER && !is_super {
            return Ok(None);
        }
        let declaration = match self.declaration_of(callee)? {
            None if is_super => inherited_member(self.analysis, &callee.path, callee.node)?
                .map(|(path, node)| Place { path: path.into(), node }),
            found => found,
        };
        let Some(declaration) = declaration else { return Ok(None) };
        let table = self.analysis.table(&declaration.path)?;
        let function = match table.kind(declaration.node) {
            K::VARIABLE_DECLARATION => {
                table.child(declaration.node, "initializer").map(|value| unwrap_expression(&table, value))
            }
            _ => Some(declaration.node),
        };
        let returned = function
            .filter(|function| is_function(table.kind(*function)) && table.child(*function, "asteriskToken").is_none())
            .and_then(|function| returned_by(&table, function));
        Ok(returned.map(|nodes| nodes.into_iter().map(|node| Item::Value(declaration.at(node))).collect()))
    }

    /// The object that a pattern takes apart.
    fn pattern_value(&mut self, pattern: &Place) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&pattern.path)?;
        let Some(holder) = table.parent(pattern.node) else { return Ok(None) };
        match table.kind(holder) {
            K::VARIABLE_DECLARATION => Ok(variable_values(&table, holder)
                .map(|nodes| nodes.into_iter().map(|node| Item::Value(pattern.at(node))).collect())),
            K::PARAMETER => self.parameter(&pattern.at(holder)),
            _ => Ok(None),
        }
    }

    pub(super) fn element_of_pattern(&mut self, element: &Place) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&element.path)?;
        let child = |name: &str| table.child(element.node, name);
        let Some(pattern) = table.parent(element.node) else { return Ok(None) };
        let first = child("initializer").map(|value| Item::Value(element.at(value)));
        if table.kind(pattern) == K::ARRAY_BINDING_PATTERN {
            let found = self.pattern_value(&element.at(pattern))?;
            return Ok(found.map(|found| found.into_iter().chain(first).collect()));
        }
        let key = child("propertyName").or_else(|| child("name")).and_then(|name| literal_key_name(&table, name));
        let (Some(key), Some(holder)) = (key, table.parent(pattern)) else { return Ok(None) };
        if child("dotDotDotToken").is_some() {
            return Ok(None);
        }
        let found = match table.kind(holder) {
            K::VARIABLE_DECLARATION => {
                table.child(holder, "initializer").map(|object| vec![Item::Property(element.at(object), vec![key])])
            }
            K::PARAMETER => self.property_of_parameter(&element.at(holder), &[key])?,
            _ => None,
        };
        Ok(found.map(|found| found.into_iter().chain(first).collect()))
    }
}
