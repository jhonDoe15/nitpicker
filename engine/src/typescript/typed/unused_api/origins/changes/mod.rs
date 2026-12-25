//! What a variable, a list or an object gets after its declaration, also through another name for it.
mod at;

use super::names::Place;
use super::trace::{ANY, DEEPEST, Followed, Item, Trace, before, function_at};
use crate::typescript::typed::unused_api::syntax::{literal_key_name, text, unwrap_expression};
use crate::typescript::typed::unused_api::uses::{contains, function_around};
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as K;
use at::{Change, changes_at, inside};
use std::collections::HashSet;

/// How many names for one value are followed.
const RENAMED: usize = 500;

fn is_returned(table: &NodeTable, node: u32) -> bool {
    table.parent(node).is_some_and(|parent| {
        table.kind(parent) == K::RETURN_STATEMENT
            || (table.kind(parent) == K::ARROW_FUNCTION && table.child(parent, "body") == Some(node))
    })
}

/// Whether a declaration gives a list that is written out, which other code can add to.
fn is_list(table: &NodeTable, declaration: u32) -> bool {
    table
        .child(declaration, "initializer")
        .is_some_and(|first| table.kind(unwrap_expression(table, first)) == K::ARRAY_LITERAL_EXPRESSION)
}

impl Trace<'_, '_> {
    /// The first value of a variable.
    pub(super) fn of_variable(&mut self, declaration: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&declaration.path)?;
        let Some(list) = table.parent(declaration.node) else {
            return Ok(None);
        };
        if table.kind(list) == K::CATCH_CLAUSE {
            return Ok(None);
        }
        let looped = table
            .parent(list)
            .filter(|statement| table.kind(*statement) == K::FOR_OF_STATEMENT);
        if let Some(looped) = looped {
            let list = table.child(looped, "expression");
            return Ok(list.map(|list| vec![Item::new(declaration.at(list), &before(ANY, names))]));
        }
        let first = table.child(declaration.node, "initializer");
        Ok(Some(
            first
                .map(|first| Item::new(declaration.at(first), names))
                .into_iter()
                .collect(),
        ))
    }

    /// The parameter that a function of the project gets the argument at `index` of a call by.
    fn parameter_of(&mut self, call: &Place, index: usize) -> Followed<Place> {
        let table = self.analysis.table(&call.path)?;
        let callee = table
            .child(call.node, "expression")
            .filter(|callee| matches!(table.kind(*callee), K::IDENTIFIER | K::PROPERTY_ACCESS_EXPRESSION));
        let Some(callee) = callee else { return Ok(None) };
        let Some(declaration) = self.declaration_of(&call.at(callee))? else {
            return Ok(None);
        };
        let table = self.analysis.table(&declaration.path)?;
        let function = function_at(&table, declaration.node);
        let found = function.and_then(|function| table.listed(function, "parameters").get(index).copied());
        let is_plain = |parameter: &u32| table.child(*parameter, "dotDotDotToken").is_none();
        Ok(found.filter(is_plain).map(|parameter| declaration.at(parameter)))
    }

    /// The uses of the variable that `declaration` declares by the name at `name`.
    fn places_named(&mut self, declaration: &Place, name: u32) -> Followed<Vec<Place>> {
        let table = self.analysis.table(&declaration.path)?;
        let scope = function_around(&table, name);
        if scope == ROOT {
            return self.names.places_of(self.analysis, declaration, Some(name));
        }
        let named = self.names.named_in(&table, &declaration.path, &text(&table, name));
        let inside = named.iter().filter(|node| contains(&table, scope, **node));
        Ok(Some(inside.map(|node| declaration.at(*node)).collect()))
    }

    /// What the value of a variable or parameter holds by these names from any time after its declaration; none when
    /// other code that it is given to may change it.
    pub(super) fn changes_of(&mut self, declaration: Place, names: &[String]) -> Followed<Vec<Item>> {
        let mut found = Vec::new();
        let (mut pending, mut seen) = (vec![(declaration, names.to_vec())], HashSet::new());
        while let Some((declaration, names)) = pending.pop() {
            if names.len() > DEEPEST + 1 || !seen.insert((declaration.clone(), names.clone())) {
                continue;
            }
            if seen.len() > RENAMED {
                return Ok(None);
            }
            let table = self.analysis.table(&declaration.path)?;
            let Some(name) = table.child(declaration.node, "name") else {
                continue;
            };
            if table.kind(name) != K::IDENTIFIER {
                pending.extend(parts_of(&table, &declaration, name, &names));
                continue;
            }
            let is_list = is_list(&table, declaration.node);
            let is_shared = is_list && function_around(&table, name) == ROOT;
            let Some(places) = self.places_named(&declaration, name)? else {
                return Ok(None);
            };
            for place in places {
                let table = self.analysis.table(&place.path)?;
                // A list of the whole file that a function gives back can be filled by its callers.
                if is_shared && is_returned(&table, place.node) {
                    return Ok(None);
                }
                for change in changes_at(&table, &place, &names, is_list) {
                    match change {
                        Change::Unknown => return Ok(None),
                        Change::Given(values, left) => {
                            found.extend(values.into_iter().map(|value| Item::new(place.at(value), &left)));
                        }
                        Change::Renamed(other, left) => pending.push((place.at(other), left)),
                        Change::Kept(name, left) => match self.declaration_of(&place.at(name))? {
                            Some(other) => pending.push((other, left)),
                            None if left == names => return Ok(None),
                            None => {}
                        },
                        Change::Argument {
                            call,
                            index,
                            names,
                            is_list,
                        } => match self.parameter_of(&place.at(call), index)? {
                            Some(parameter) => pending.push((parameter, names)),
                            None if is_list => return Ok(None),
                            None => {}
                        },
                    }
                }
            }
        }
        Ok(Some(found))
    }
}

/// The declarations in a pattern that get what `names` lead to in the value it takes apart, each with the names left.
fn parts_of(table: &NodeTable, holder: &Place, pattern: u32, names: &[String]) -> Vec<(Place, Vec<String>)> {
    let is_array = table.kind(pattern) == K::ARRAY_BINDING_PATTERN;
    let part = |element: u32| {
        let own = table
            .child(element, "propertyName")
            .or_else(|| table.child(element, "name"))?;
        let key = literal_key_name(table, own).filter(|_| !is_array);
        let left = match table.child(element, "dotDotDotToken") {
            Some(_) => Some(names.to_vec()),
            None => inside(names, key.as_deref().unwrap_or(ANY)),
        };
        left.map(|left| (holder.at(element), left))
    };
    table.listed(pattern, "elements").into_iter().filter_map(part).collect()
}
