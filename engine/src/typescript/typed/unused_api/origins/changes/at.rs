//! What the code around a use of a variable does with the value, or with something inside it.
use crate::typescript::typed::unused_api::origins::names::Place;
use crate::typescript::typed::unused_api::origins::trace::{ANY, BELOW, before};
use crate::typescript::typed::unused_api::origins::values::{KEEPING, SINGLE, list_given_to};
use crate::typescript::typed::unused_api::syntax::{callee_name, literal_key_name, text, unwrap_expression};
use crate::typescript::typed::unused_api::uses::ASSIGNING;
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;

/// Methods that add their arguments to the list, set or map they are called on.
const ADDING: [&str; 7] = ["add", "fill", "push", "set", "splice", "unshift", "with"];
/// Methods that give back the same list, and not a new one with the same entries.
const SAME: [&str; 2] = ["reverse", "sort"];

/// What happens to the value, each with the names that lead from there to what is looked for.
pub enum Change {
    /// These values are given to it.
    Given(Vec<u32>, Vec<String>),
    /// This declaration is another name for it.
    Renamed(u32, Vec<String>),
    /// This variable, by a use of it, gets it.
    Kept(u32, Vec<String>),
    /// This call gets it as its argument at this position; `is_list` when code that is not followed can add to it.
    Argument {
        call: u32,
        index: usize,
        names: Vec<String>,
        is_list: bool,
    },
    Unknown,
}

/// What is left of `names` inside the part that `step` leads to; none when they lead elsewhere.
pub fn inside(names: &[String], step: &str) -> Option<Vec<String>> {
    match names.first() {
        Some(first) if first == BELOW => Some(names.to_vec()),
        Some(first) if first == ANY || first == step => Some(names[1..].to_vec()),
        _ => (step == ANY).then(|| names.to_vec()),
    }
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

/// The variable that an assignment to `left` changes, and the names that lead from it to the new value.
fn assigned_member(table: &NodeTable, left: u32, names: Vec<String>) -> Option<(u32, Vec<String>)> {
    let (mut left, mut names) = (unwrap_expression(table, left), names);
    while table.kind(left) == K::PROPERTY_ACCESS_EXPRESSION {
        names = before(&callee_name(table, left)?, &names);
        left = unwrap_expression(table, table.child(left, "expression")?);
    }
    (table.kind(left) == K::IDENTIFIER).then_some((left, names))
}

/// Follows one use of a variable outwards.
struct Walk<'t> {
    table: &'t NodeTable,
    node: u32,
    names: Vec<String>,
    /// Whether code that is not followed can add to the value.
    is_list: bool,
    /// Where to go on with other names after the walk, because a key is worked out at run time.
    others: Vec<(u32, Vec<String>)>,
    found: Vec<Change>,
}

/// What happens to the value that `used` names; `is_list` when other code can add to it.
pub fn changes_at(table: &NodeTable, used: &Place, names: &[String], is_list: bool) -> Vec<Change> {
    let mut walk = Walk {
        table,
        node: used.node,
        names: names.to_vec(),
        is_list,
        others: Vec::new(),
        found: Vec::new(),
    };
    loop {
        while let Some(next) = table.parent(walk.node).and_then(|parent| walk.step(parent)) {
            walk.node = next;
        }
        let Some((node, names)) = walk.others.pop() else {
            return walk.found;
        };
        (walk.node, walk.names, walk.is_list) = (node, names, false);
    }
}

impl Walk<'_> {
    fn end(&mut self, change: Change) -> Option<u32> {
        self.found.push(change);
        None
    }

    fn enter(&mut self, step: &str) -> Option<()> {
        self.names = inside(&self.names, step)?;
        Some(())
    }

    /// Notes what `parent` does with the value and gives the node that has it next, if any.
    fn step(&mut self, parent: u32) -> Option<u32> {
        let (table, node) = (self.table, self.node);
        let holds = |name: &str| table.child(parent, name) == Some(node);
        match table.kind(parent) {
            K::PROPERTY_ACCESS_EXPRESSION if holds("expression") => return self.member(parent),
            K::ELEMENT_ACCESS_EXPRESSION if holds("expression") => {
                let key = table
                    .child(parent, "argumentExpression")
                    .filter(|key| table.kind(*key) == K::STRING_LITERAL)
                    .and_then(|key| literal_key_name(table, key));
                let is_named = |first: &&String| *first != BELOW && *first != ANY;
                if key.is_none() && self.names.first().as_ref().is_some_and(is_named) {
                    self.others.push((parent, self.names[1..].to_vec()));
                }
                self.enter(key.as_deref().unwrap_or(ANY))?;
            }
            K::VARIABLE_DECLARATION if holds("initializer") => {
                return self.end(Change::Renamed(parent, self.names.clone()));
            }
            K::FOR_OF_STATEMENT if holds("initializer") => return self.end(Change::Unknown),
            K::FOR_OF_STATEMENT if holds("expression") => {
                let list = table
                    .child(parent, "initializer")
                    .map(|list| table.listed(list, "declarations"));
                self.enter(ANY)?;
                return self.end(match list.and_then(|list| list.first().copied()) {
                    Some(entry) => Change::Renamed(entry, self.names.clone()),
                    None => Change::Unknown,
                });
            }
            K::CONDITIONAL_EXPRESSION if !holds("condition") => {}
            _ if is_assignment(table, parent) => return self.assignment(parent),
            K::BINARY_EXPRESSION => {}
            K::CALL_EXPRESSION if !holds("expression") => return self.argument(parent),
            K::ARRAY_LITERAL_EXPRESSION if is_gone_through(table, parent) => return self.end(Change::Unknown),
            _ if is_target(table, node) || is_target(table, parent) => return self.end(Change::Unknown),
            _ if unwrap_expression(table, parent) != parent => {}
            _ => return self.holder(parent),
        }
        Some(parent)
    }

    /// `value.name` and `value.name(...)`.
    fn member(&mut self, access: u32) -> Option<u32> {
        let table = self.table;
        let name = callee_name(table, access).unwrap_or_default();
        let call = table
            .parent(access)
            .filter(|call| table.kind(*call) == K::CALL_EXPRESSION && table.child(*call, "expression") == Some(access));
        let Some(call) = call else {
            self.enter(&name)?;
            return Some(access);
        };
        let arguments = table.listed(call, "arguments");
        let entry = inside(&self.names, ANY);
        if ADDING.contains(&name.as_str()) {
            return self.end(Change::Given(arguments, entry?));
        }
        let each = arguments
            .iter()
            .find(|function| list_given_to(table, **function) == Some(self.node))
            .and_then(|function| table.listed(*function, "parameters").first().copied());
        if let Some((each, names)) = each.zip(entry) {
            self.found.push(Change::Renamed(each, names));
        }
        if !KEEPING.contains(&name.as_str()) {
            return None;
        }
        self.is_list &= SAME.contains(&name.as_str());
        if SINGLE.contains(&name.as_str()) {
            self.enter(ANY)?;
        }
        Some(call)
    }

    fn assignment(&mut self, assignment: u32) -> Option<u32> {
        let table = self.table;
        let left = table.child(assignment, "left")?;
        if left == self.node {
            let values = table.child(assignment, "right").into_iter().collect();
            self.found.push(Change::Given(values, self.names.clone()));
            // `(all ||= []).push(...)` goes on with the same value.
            let is_kept = |outer: &u32| unwrap_expression(table, *outer) != *outer;
            return table.parent(assignment).filter(is_kept).map(|_| assignment);
        }
        let (name, names) = match assigned_member(table, left, self.names.clone()) {
            Some(found) if !self.is_list || found.1 == self.names => found,
            _ if self.is_list => return self.end(Change::Unknown),
            _ => return None,
        };
        self.end(Change::Kept(name, names))
    }

    /// The value is an argument of a call.
    fn argument(&mut self, call: u32) -> Option<u32> {
        let arguments = self.table.listed(call, "arguments");
        let callee = self.table.child(call, "expression");
        let name = callee.and_then(|callee| callee_name(self.table, callee));
        let names = self.names.clone();
        let Some(index) = arguments.iter().position(|argument| *argument == self.node) else {
            return self.end(Change::Unknown);
        };
        self.end(match name.as_deref() {
            Some("defineProperty") if index == 0 && arguments.len() == 3 => {
                let key = literal_key_name(self.table, arguments[1]);
                let left = inside(&names, key.as_deref().unwrap_or(ANY))?;
                Change::Given(vec![arguments[2]], before("value", &left))
            }
            Some("assign") if index == 0 => Change::Given(arguments[1..].to_vec(), names),
            _ => Change::Argument {
                call,
                index,
                names,
                is_list: self.is_list,
            },
        })
    }

    /// The value goes into a list or an object that is written out, under a name of its own or with all its entries.
    fn holder(&mut self, parent: u32) -> Option<u32> {
        let table = self.table;
        if self.names.is_empty() {
            return None;
        }
        self.is_list = false;
        match table.kind(parent) {
            K::ARRAY_LITERAL_EXPRESSION => {
                self.names = before(ANY, &self.names);
                Some(parent)
            }
            K::PROPERTY_ASSIGNMENT | K::SHORTHAND_PROPERTY_ASSIGNMENT => {
                let key = table.child(parent, "name").and_then(|name| match table.kind(name) {
                    K::IDENTIFIER => Some(text(table, name)),
                    _ => literal_key_name(table, name),
                });
                self.names = before(key.as_deref().unwrap_or(ANY), &self.names);
                table.parent(parent)
            }
            K::SPREAD_ELEMENT | K::SPREAD_ASSIGNMENT => table.parent(parent).filter(|outer| {
                matches!(
                    table.kind(*outer),
                    K::ARRAY_LITERAL_EXPRESSION | K::OBJECT_LITERAL_EXPRESSION
                )
            }),
            _ => None,
        }
    }
}
