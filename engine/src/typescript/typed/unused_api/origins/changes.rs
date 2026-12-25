//! What a variable, a list or an object gets after its declaration, also through another name for it.
use super::names::Place;
use super::trace::{ANY, BELOW, Followed, Item, Trace, before, function_at};
use super::values::list_given_to;
use crate::typescript::typed::unused_api::syntax::{callee_name, literal_key_name, text, unwrap_expression};
use crate::typescript::typed::unused_api::uses::{ASSIGNING, contains, function_around};
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;

/// Methods that add their arguments to the list, set or map they are called on.
const ADDING: [&str; 7] = ["add", "fill", "push", "set", "splice", "unshift", "with"];

/// What the code around a use of a variable does with the value or with something inside it.
enum Change {
    Nothing,
    /// These values are given to what the names lead to.
    Given(Vec<u32>, Vec<String>),
    /// This declaration is another name for what the names lead to.
    Renamed(u32, Vec<String>),
    /// This variable, by a use of it, gets what the names lead to.
    Kept(u32, Vec<String>),
    /// This call gets what the names lead to, as its argument at this position.
    Argument(u32, usize, Vec<String>),
    Unknown,
}

/// What is left of `names` inside the part that `path` leads to; none when they lead elsewhere.
fn left_of(names: &[String], path: &[String]) -> Option<Vec<String>> {
    let mut names = names;
    for step in path {
        match names.first() {
            Some(first) if first == BELOW => return Some(names.to_vec()),
            Some(first) if first == ANY || first == step => names = &names[1..],
            _ if step == ANY => {}
            _ => return None,
        }
    }
    Some(names.to_vec())
}

fn is_assignment(table: &NodeTable, node: u32) -> bool {
    table.kind(node) == K::BINARY_EXPRESSION
        && table
            .child(node, "operatorToken")
            .is_some_and(|operator| ASSIGNING.contains(&table.kind(operator)))
}

/// Whether a list or object that is written out stands left of an assignment, which takes a value apart.
fn is_target(table: &NodeTable, node: u32) -> bool {
    std::iter::successors(Some(node), |node| table.parent(*node))
        .take_while(|node| {
            matches!(
                table.kind(*node),
                K::ARRAY_LITERAL_EXPRESSION
                    | K::OBJECT_LITERAL_EXPRESSION
                    | K::PROPERTY_ASSIGNMENT
                    | K::SHORTHAND_PROPERTY_ASSIGNMENT
                    | K::SPREAD_ELEMENT
                    | K::SPREAD_ASSIGNMENT
            )
        })
        .any(|node| {
            table.parent(node).is_some_and(|parent| {
                (is_assignment(table, parent) && table.child(parent, "left") == Some(node))
                    || (table.kind(parent) == K::FOR_OF_STATEMENT && table.child(parent, "initializer") == Some(node))
            })
        })
}

/// Whether code goes through a list right where it is written: `for (const row of [first, second])`.
fn is_gone_through(table: &NodeTable, list: u32) -> bool {
    table.parent(list).is_some_and(|outer| {
        matches!(table.kind(outer), K::FOR_OF_STATEMENT | K::PROPERTY_ACCESS_EXPRESSION)
            && table.child(outer, "expression") == Some(list)
    })
}

fn is_returned(table: &NodeTable, node: u32) -> bool {
    table.parent(node).is_some_and(|parent| {
        table.kind(parent) == K::RETURN_STATEMENT
            || (table.kind(parent) == K::ARROW_FUNCTION && table.child(parent, "body") == Some(node))
    })
}

/// What a call does with the value at `node`, one of its arguments.
fn change_by_call(table: &NodeTable, call: u32, node: u32, path: Vec<String>) -> Change {
    let arguments = table.listed(call, "arguments");
    let name = table
        .child(call, "expression")
        .and_then(|callee| callee_name(table, callee));
    let Some(index) = arguments.iter().position(|argument| *argument == node) else {
        return Change::Unknown;
    };
    match name.as_deref() {
        Some("assign") if index == 0 => Change::Given(arguments[1..].to_vec(), path),
        _ => Change::Argument(call, index, path),
    }
}

/// What happens to the value that `used` names; `is_list` when other code can add to it.
fn change_at(table: &NodeTable, used: u32, is_list: bool) -> Change {
    let (mut node, mut path) = (used, Vec::new());
    loop {
        let Some(parent) = table.parent(node) else {
            return Change::Nothing;
        };
        let holds = |name: &str| table.child(parent, name) == Some(node);
        match table.kind(parent) {
            K::PROPERTY_ACCESS_EXPRESSION if holds("expression") => {
                let name = table
                    .child(parent, "name")
                    .map(|name| text(table, name))
                    .unwrap_or_default();
                let call = table.parent(parent).filter(|call| {
                    table.kind(*call) == K::CALL_EXPRESSION && table.child(*call, "expression") == Some(parent)
                });
                let Some(call) = call else {
                    path.push(name);
                    node = parent;
                    continue;
                };
                let arguments = table.listed(call, "arguments");
                if ADDING.contains(&name.as_str()) {
                    path.push(ANY.to_string());
                    return Change::Given(arguments, path);
                }
                let each = arguments
                    .iter()
                    .find(|function| list_given_to(table, **function) == Some(node));
                let entry = each.and_then(|function| table.listed(*function, "parameters").first().copied());
                path.push(ANY.to_string());
                return entry.map_or(Change::Nothing, |entry| Change::Renamed(entry, path));
            }
            K::ELEMENT_ACCESS_EXPRESSION if holds("expression") => {
                let key = table
                    .child(parent, "argumentExpression")
                    .filter(|key| table.kind(*key) == K::STRING_LITERAL);
                path.push(
                    key.and_then(|key| literal_key_name(table, key))
                        .unwrap_or_else(|| ANY.to_string()),
                );
            }
            K::VARIABLE_DECLARATION if holds("initializer") => return Change::Renamed(parent, path),
            K::FOR_OF_STATEMENT if holds("initializer") => return Change::Unknown,
            K::FOR_OF_STATEMENT if holds("expression") => {
                let list = table
                    .child(parent, "initializer")
                    .map(|list| table.listed(list, "declarations"));
                path.push(ANY.to_string());
                return match list.and_then(|list| list.first().copied()) {
                    Some(entry) => Change::Renamed(entry, path),
                    None => Change::Unknown,
                };
            }
            K::CONDITIONAL_EXPRESSION if !holds("condition") => {}
            _ if is_assignment(table, parent) => {
                if holds("left") {
                    // `(all ||= []).push(...)` goes on with the same value.
                    let is_kept = table
                        .parent(parent)
                        .is_some_and(|outer| unwrap_expression(table, outer) != outer);
                    let given = Change::Given(table.child(parent, "right").into_iter().collect(), path.clone());
                    if !is_kept {
                        return given;
                    }
                } else {
                    let left = table.child(parent, "left").map(|left| unwrap_expression(table, left));
                    return match left.filter(|left| table.kind(*left) == K::IDENTIFIER) {
                        Some(left) => Change::Kept(left, path),
                        None if is_list => Change::Unknown,
                        None => Change::Nothing,
                    };
                }
            }
            K::BINARY_EXPRESSION => {}
            K::CALL_EXPRESSION if !holds("expression") => return change_by_call(table, parent, node, path),
            K::ARRAY_LITERAL_EXPRESSION if is_gone_through(table, parent) => return Change::Unknown,
            _ if is_target(table, node) || is_target(table, parent) => return Change::Unknown,
            _ if unwrap_expression(table, parent) != parent => {}
            _ => return Change::Nothing,
        }
        node = parent;
    }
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
            if !seen.insert((declaration.clone(), names.clone())) {
                continue;
            }
            let table = self.analysis.table(&declaration.path)?;
            let Some(name) = table.child(declaration.node, "name") else {
                continue;
            };
            if table.kind(name) != K::IDENTIFIER {
                for (element, path) in parts_of(&table, name) {
                    let left = left_of(&names, &path);
                    pending.extend(left.map(|left| (declaration.at(element), left)));
                }
                continue;
            }
            let is_list = is_list(&table, declaration.node);
            let Some(places) = self.places_named(&declaration, name)? else {
                return Ok(None);
            };
            for place in places {
                let table = self.analysis.table(&place.path)?;
                match change_at(&table, place.node, is_list) {
                    Change::Nothing if is_list && is_returned(&table, place.node) => {
                        // A list of the whole file that a function gives back can be filled by its callers.
                        if function_around(&*self.analysis.table(&declaration.path)?, name) == ROOT {
                            return Ok(None);
                        }
                    }
                    Change::Nothing => {}
                    Change::Unknown => return Ok(None),
                    Change::Argument(call, index, path) => {
                        let Some(left) = left_of(&names, &path) else { continue };
                        match self.parameter_of(&place.at(call), index)? {
                            Some(parameter) => pending.push((parameter, left)),
                            None if is_list => return Ok(None),
                            None => {}
                        }
                    }
                    Change::Given(values, path) => {
                        let Some(left) = left_of(&names, &path) else { continue };
                        found.extend(values.into_iter().map(|value| Item::new(place.at(value), &left)));
                    }
                    Change::Renamed(other, path) => {
                        pending.extend(left_of(&names, &path).map(|left| (place.at(other), left)));
                    }
                    Change::Kept(name, path) => {
                        let Some(left) = left_of(&names, &path) else { continue };
                        let Some(other) = self.declaration_of(&place.at(name))? else {
                            return Ok(None);
                        };
                        pending.push((other, left));
                    }
                }
            }
        }
        Ok(Some(found))
    }
}

/// The names that a pattern declares, each with what leads to its value.
fn parts_of(table: &NodeTable, pattern: u32) -> Vec<(u32, Vec<String>)> {
    let is_array = table.kind(pattern) == K::ARRAY_BINDING_PATTERN;
    let part = |element: u32| {
        let own = table
            .child(element, "propertyName")
            .or_else(|| table.child(element, "name"))?;
        let is_rest = table.child(element, "dotDotDotToken").is_some();
        let key = literal_key_name(table, own)
            .filter(|_| !is_array)
            .unwrap_or_else(|| ANY.to_string());
        Some((element, if is_rest { Vec::new() } else { vec![key] }))
    };
    table.listed(pattern, "elements").into_iter().filter_map(part).collect()
}
