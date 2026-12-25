//! `changed-entry.mts`: whether a stored value is the entry that was read, combined with the inputs the key leaves out.
use super::super::scope_names::{identifiers_in, reached_variables};
use super::super::writes::write_exprs;
use super::stores::{Store, method_name};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const TESTS: &[&str] = &["!", "typeof", "==", "!=", "===", "!==", "<", "<=", ">", ">=", "in"];

/// The value itself, or an expression written to a variable it reads.
#[derive(Clone, Copy, PartialEq)]
struct Part<'v> {
    expression: Node<'v>,
    target: Option<SymbolId>,
}

#[derive(Clone, Copy)]
struct Use<'v> {
    node: Node<'v>,
    part: Part<'v>,
}

#[derive(PartialEq)]
enum Place {
    Combined,
    Whole,
    Apart,
}

/// The inputs that the key leaves out, and those it has.
#[derive(Clone, Copy)]
pub struct Inputs<'c> {
    pub missing: &'c [SymbolId],
    pub in_key: &'c [SymbolId],
}

fn reads<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>, node: Node<'v>, wanted: &[SymbolId]) -> bool {
    reached_variables(scopes, node, function)
        .iter()
        .any(|(symbol, _)| wanted.contains(symbol))
}

/// `isComputed`: the value is computed from the inputs of the key and a missing one, so it is not just a new item.
pub fn is_computed<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>, inputs: Inputs, value: Node<'v>) -> bool {
    reads(scopes, function, value, inputs.missing) && reads(scopes, function, value, inputs.in_key)
}

struct ChangedEntry<'c, 'a, 'v> {
    scopes: &'c Scopes<'a, 'v>,
    function: Node<'v>,
    inputs: Inputs<'c>,
    parts: Vec<Part<'v>>,
    readers: Vec<Node<'v>>,
}

impl<'v> ChangedEntry<'_, '_, 'v> {
    fn reads_input(&self, node: Node<'v>) -> bool {
        reads(self.scopes, self.function, node, self.inputs.missing)
    }

    fn reads_entry(&self, node: Node<'v>) -> bool {
        let reached = reached_variables(self.scopes, node, self.function);
        let written = self.parts.iter().filter(|part| {
            part.target
                .is_some_and(|target| reached.iter().any(|(symbol, _)| *symbol == target))
        });
        std::iter::once(node)
            .chain(written.map(|part| part.expression))
            .any(|value| value.descendants().iter().any(|child| self.readers.contains(child)))
    }

    /// `standsBesideNewValue`: a part of the entry next to a value that is computed anew.
    fn stands_beside_new_value(&self, child: Node<'v>, parent: Node<'v>) -> bool {
        if parent.is("ObjectExpression") {
            let computed = |property: Node<'v>| is_computed(self.scopes, self.function, self.inputs, property);
            return parent
                .nodes("properties")
                .into_iter()
                .any(|property| property != child && computed(property) && !self.reads_entry(property));
        }
        if !parent.is("CallExpression") {
            return false;
        }
        let arguments = parent.nodes("arguments");
        let Some(at) = arguments.iter().position(|argument| *argument == child) else {
            return false;
        };
        let (before, after) = (&arguments[..at], &arguments[at + 1..]);
        before.iter().any(|argument| self.reads_input(*argument))
            && before
                .iter()
                .any(|argument| reads(self.scopes, self.function, *argument, self.inputs.in_key))
            && !after.iter().any(|argument| self.reads_input(*argument))
    }

    fn place_of(&self, held: Use<'v>) -> Place {
        let mut child = held.node;
        while child != held.part.expression {
            let Some(parent) = child.parent() else {
                return Place::Whole;
            };
            if parent
                .text("operator")
                .is_some_and(|operator| TESTS.contains(&operator.as_ref()))
            {
                return Place::Apart;
            }
            let siblings = parent.children();
            if siblings
                .into_iter()
                .any(|sibling| sibling != child && self.reads_input(sibling))
            {
                let fallback = matches!(parent.kind(), "ConditionalExpression" | "LogicalExpression");
                return if fallback || self.stands_beside_new_value(child, parent) {
                    Place::Apart
                } else {
                    Place::Combined
                };
            }
            child = parent;
        }
        Place::Whole
    }

    fn uses_of(&self, symbol: SymbolId, parts: &[Part<'v>]) -> Vec<Use<'v>> {
        parts
            .iter()
            .flat_map(|part| {
                let read = identifiers_in(part.expression)
                    .into_iter()
                    .filter(|identifier| variable_of(self.scopes, *identifier) == Some(symbol));
                read.map(|node| Use { node, part: *part }).collect::<Vec<_>>()
            })
            .collect()
    }

    /// The reads of the variable that holds the entry; only its own changes when it is also computed from the inputs.
    fn held_uses(&self, part: Part<'v>, target: SymbolId) -> Vec<Use<'v>> {
        let own: Vec<Part> = self
            .parts
            .iter()
            .copied()
            .filter(|other| other.target == Some(target))
            .collect();
        let also_computed = own.iter().any(|other| {
            *other != part && self.uses_of(target, &[*other]).is_empty() && self.reads_input(other.expression)
        });
        self.uses_of(target, if also_computed { &own } else { &self.parts })
    }

    fn made_from(&self) -> bool {
        let mut pending: Vec<Use> = Vec::new();
        for part in &self.parts {
            let inner = part
                .expression
                .descendants()
                .into_iter()
                .filter(|node| self.readers.contains(node));
            pending.extend(inner.map(|node| Use { node, part: *part }));
        }
        let mut followed: Vec<SymbolId> = Vec::new();
        while let Some(held) = pending.pop() {
            match (self.place_of(held), held.part.target) {
                (Place::Combined, _) => return true,
                (Place::Whole, Some(target)) if !followed.contains(&target) => {
                    followed.push(target);
                    pending.extend(self.held_uses(held.part, target));
                }
                _ => {}
            }
        }
        false
    }
}

/// `isChangedEntry`: the store changes the entry that was read, so the missing inputs only add to it.
pub fn is_changed_entry<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>, store: &Store<'v>, inputs: Inputs) -> bool {
    let mut parts = vec![Part {
        expression: store.value,
        target: None,
    }];
    for (symbol, _) in reached_variables(scopes, store.value, function) {
        parts.extend(write_exprs(scopes, symbol).into_iter().map(|expression| Part {
            expression,
            target: Some(symbol),
        }));
    }
    let readers: Vec<Node> = store
        .readers
        .iter()
        .copied()
        .filter(|read| method_name(*read).as_deref() == Some("get"))
        .collect();
    ChangedEntry {
        scopes,
        function,
        inputs,
        parts,
        readers,
    }
    .made_from()
}
