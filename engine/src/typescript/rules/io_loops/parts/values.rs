//! `part-values.mts`: what still is the whole part of a list, and the variables that hold a value made from one.
use super::has_array_type;
use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::loop_repeats::names::{callee_name, descendants, never};
use crate::typescript::rules::support::nodes::{TYPE_WRAPPERS, wrapped};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::type_flags;
use oxc_semantic::SymbolId;
use std::cell::RefCell;

const ONE_ITEM_METHODS: [&str; 7] = ["at", "find", "findLast", "findIndex", "indexOf", "pop", "shift"];
const LIST_METHODS: [&str; 14] = [
    "map",
    "filter",
    "flat",
    "flatMap",
    "slice",
    "concat",
    "sort",
    "toSorted",
    "reverse",
    "toReversed",
    "entries",
    "values",
    "keys",
    "join",
];
const LIST_PROPERTIES: [&str; 7] = ["items", "rows", "records", "entries", "values", "ids", "data"];
const MEASURES: [&str; 9] = [
    "count", "size", "length", "sum", "total", "first", "last", "find", "pick",
];
const SCALARS: u32 =
    type_flags::STRING_LIKE | type_flags::NUMBER_LIKE | type_flags::BOOLEAN_LIKE | type_flags::BIG_INT_LIKE;

/// What the types and the scopes of a file say about its parts; a question without an answer gives `None`.
#[derive(Clone, Copy)]
pub struct Values<'q, 'a, 'v> {
    pub types: &'q RefCell<Types>,
    pub scopes: &'q Scopes<'a, 'v>,
}

fn is_wrapped(node: Node, parent: Node) -> bool {
    wrapped(parent, TYPE_WRAPPERS) == Some(node)
}

fn called_member(member: Node) -> Option<Node> {
    member
        .parent()
        .filter(|parent| parent.is("CallExpression") && parent.node("callee") == Some(member))
}

fn is_object_of(node: Node, parent: Node) -> bool {
    parent.is("MemberExpression") && parent.node("object") == Some(node)
}

fn measures(name: &str) -> bool {
    let name = name.to_lowercase();
    MEASURES.iter().any(|measure| name.starts_with(measure))
}

impl<'v> Values<'_, '_, 'v> {
    pub fn is_text(&self, node: Node) -> bool {
        self.types
            .borrow_mut()
            .has_only_type_flags(node, type_flags::STRING_LIKE)
    }

    fn is_list_property(&self, member: Node) -> Option<bool> {
        Some(
            !member.flag("computed")
                && (LIST_PROPERTIES.contains(&callee_name(Some(member)).as_str())
                    || has_array_type(self.types, member)?),
        )
    }

    fn whole_parent(&self, node: Node<'v>) -> Option<Option<Node<'v>>> {
        let Some(parent) = node.parent() else { return Some(None) };
        if is_wrapped(node, parent) {
            return Some(Some(parent));
        }
        if !is_object_of(node, parent) {
            return Some(None);
        }
        if let Some(called) = called_member(parent) {
            return Some(Some(called).filter(|_| !ONE_ITEM_METHODS.contains(&callee_name(Some(parent)).as_str())));
        }
        let listed = self.is_list_property(parent)?;
        Some(Some(parent).filter(|_| listed))
    }

    /// `isWholePart`: the reference is not read for one item, its length or another single value.
    pub fn is_whole_part(&self, identifier: Node<'v>) -> Option<bool> {
        let mut reached = identifier;
        while let Some(parent) = self.whole_parent(reached)? {
            reached = parent;
        }
        Some(!reached.parent().is_some_and(|parent| is_object_of(reached, parent)))
    }

    fn takes_whole(&self, call: Node, node: Node) -> bool {
        call.nodes("arguments").contains(&node)
            && !measures(&callee_name(call.node("callee")))
            && !self.types.borrow_mut().has_only_type_flags(call, SCALARS)
    }

    fn made_from(&self, node: Node<'v>) -> Option<Option<Node<'v>>> {
        let Some(parent) = node.parent() else { return Some(None) };
        let holds = match parent.kind() {
            "SpreadElement" | "ArrayExpression" | "ObjectExpression" | "LogicalExpression" => true,
            "Property" => parent.node("value") == Some(node),
            "ConditionalExpression" => parent.node("test") != Some(node),
            "MemberExpression" if is_object_of(node, parent) => {
                let listed = LIST_METHODS.contains(&callee_name(Some(parent)).as_str());
                if let Some(called) = called_member(parent).filter(|_| listed) {
                    return Some(Some(called));
                }
                self.is_list_property(parent)?
            }
            "CallExpression" | "NewExpression" => self.takes_whole(parent, node),
            _ => is_wrapped(node, parent),
        };
        Some(Some(parent).filter(|_| holds))
    }

    /// `isMadeFrom`: the value is the part itself or something made from the whole of it.
    pub fn is_made_from(&self, value: Node<'v>, part: Node<'v>) -> Option<bool> {
        let mut reached = Some(part).filter(|part| value.contains(*part));
        while let Some(node) = reached {
            if node == value {
                return Some(true);
            }
            reached = self.made_from(node)?;
        }
        Some(false)
    }

    fn holds_part(&self, value: Node<'v>, parts: &[SymbolId]) -> Option<bool> {
        for part in parts {
            for reference in self.scopes.references(*part) {
                if self.is_made_from(value, reference.identifier)? {
                    return Some(true);
                }
            }
        }
        Some(false)
    }

    /// `withMadeValues`: the parts and the variables the pass fills with a value made from one of them.
    pub fn with_made(&self, mut parts: Vec<SymbolId>, found: &Site<'v>) -> Option<Vec<SymbolId>> {
        let Some(body) = found.node().node("body").filter(|_| !parts.is_empty()) else {
            return Some(parts);
        };
        for node in descendants(body, never) {
            let (target, value) = match node.kind() {
                "VariableDeclarator" => (node.node("id"), node.node("init")),
                "AssignmentExpression" if node.text("operator").as_deref() == Some("=") => {
                    (node.node("left"), node.node("right"))
                }
                _ => continue,
            };
            let (Some(target), Some(value)) = (target.filter(|target| target.is("Identifier")), value) else {
                continue;
            };
            if self.holds_part(value, &parts)? {
                let variable = target
                    .name()
                    .and_then(|name| self.scopes.variable_by_name(&name, target.start()));
                parts.extend(variable.filter(|variable| !parts.contains(variable)));
            }
        }
        Some(parts)
    }
}
