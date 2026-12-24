//! `changed-entry.mts`: whether a stored value is the entry that was read, combined with the inputs the key leaves out.
use super::super::scope_names::{identifiers_in, reached_variables};
use super::super::writes::write_exprs;
use super::stores::{method_name, Store};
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

struct ChangedEntry<'c, 'a, 'v> {
    scopes: &'c Scopes<'a, 'v>,
    function: Node<'v>,
    inputs: &'c [SymbolId],
    parts: Vec<Part<'v>>,
}

impl<'v> ChangedEntry<'_, '_, 'v> {
    fn reads_input(&self, node: Node<'v>) -> bool {
        reached_variables(self.scopes, node, self.function).iter().any(|(symbol, _)| self.inputs.contains(symbol))
    }

    fn place_of(&self, held: Use<'v>) -> Place {
        let mut child = held.node;
        while child != held.part.expression {
            let Some(parent) = child.parent() else { return Place::Whole };
            if parent.text("operator").is_some_and(|operator| TESTS.contains(&operator.as_ref())) {
                return Place::Apart;
            }
            let siblings = parent.children();
            if siblings.into_iter().any(|sibling| sibling != child && self.reads_input(sibling)) {
                let fallback = matches!(parent.kind(), "ConditionalExpression" | "LogicalExpression");
                return if fallback { Place::Apart } else { Place::Combined };
            }
            child = parent;
        }
        Place::Whole
    }

    fn uses_of(&self, symbol: SymbolId, parts: &[Part<'v>]) -> Vec<Use<'v>> {
        parts
            .iter()
            .flat_map(|part| {
                let read = identifiers_in(part.expression).into_iter().filter(|identifier| variable_of(self.scopes, *identifier) == Some(symbol));
                read.map(|node| Use { node, part: *part }).collect::<Vec<_>>()
            })
            .collect()
    }

    /// The reads of the variable that holds the entry; only its own changes when it is also computed from the inputs.
    fn held_uses(&self, part: Part<'v>, target: SymbolId) -> Vec<Use<'v>> {
        let own: Vec<Part> = self.parts.iter().copied().filter(|other| other.target == Some(target)).collect();
        let also_computed = own.iter().any(|other| *other != part && self.uses_of(target, &[*other]).is_empty() && self.reads_input(other.expression));
        self.uses_of(target, if also_computed { &own } else { &self.parts })
    }

    fn made_from(&self, reads: &[Node<'v>]) -> bool {
        let mut pending: Vec<Use> = Vec::new();
        for part in &self.parts {
            let inner = part.expression.descendants().into_iter().filter(|node| reads.contains(node));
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

/// `isChangedEntry`.
pub fn is_changed_entry<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>, store: &Store<'v>, inputs: &[SymbolId]) -> bool {
    let mut parts = vec![Part { expression: store.value, target: None }];
    for (symbol, _) in reached_variables(scopes, store.value, function) {
        parts.extend(write_exprs(scopes, symbol).into_iter().map(|expression| Part { expression, target: Some(symbol) }));
    }
    let reads: Vec<Node> = store.readers.iter().copied().filter(|read| method_name(*read).as_deref() == Some("get")).collect();
    ChangedEntry { scopes, function, inputs, parts }.made_from(&reads)
}
