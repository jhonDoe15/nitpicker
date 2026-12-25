//! The code javac writes for a `switch` statement on an `int`-like value (`int`, `short`, `byte`, `char` or their
//! boxes) or an enum, with constant labels: the selector, a `tableswitch` or `lookupswitch` (padded to a multiple of
//! four from the start of the method), and the bodies, each followed by a `goto` to the end unless it is the last.
//! An enum declared in the same outermost class switches on `ordinal()`; any other enum goes through a
//! `$SwitchMap` array that numbers the labels 1, 2, ... in `case` order. Strings, patterns, `null` and qualified
//! enum labels are not modelled: `switch` returns false and the caller counts the statement as large.
use super::super::dead::slots::completes;
use super::size::Size;
use crate::engine::source::{ancestor, children, named_children, parent, walk};
use crate::java::types::constant::Constant;
use crate::java::types::model::Type;
use tree_sitter::Node;

const INT_LIKE: &[&str] = &["int", "short", "byte", "char"];
const BOXES: &[&str] = &[
    "java.lang.Integer",
    "java.lang.Short",
    "java.lang.Byte",
    "java.lang.Character",
];
const TYPES: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

impl<'t> Size<'_, '_, 't> {
    /// The ordinals of the constants of an enum declared in the same outermost class as `at`, by name.
    fn ordinals(&self, at: Node<'t>, name: &str) -> Option<Vec<String>> {
        let mut outer = at;
        while let Some(next) = ancestor(outer, TYPES) {
            outer = next;
        }
        let mut found = None;
        walk(outer, |node| {
            if node.kind() != "enum_declaration" || found.is_some() {
                return;
            }
            let mut chain = Vec::new();
            let mut around = Some(node);
            while let Some(current) = around {
                if TYPES.contains(&current.kind()) {
                    chain.extend(
                        current
                            .child_by_field_name("name")
                            .map(|name| self.context.text(name).to_string()),
                    );
                }
                around = parent(current);
            }
            chain.reverse();
            if name.replace('$', ".").ends_with(&chain.join(".")) {
                let constants = node.child_by_field_name("body").map(|body| {
                    named_children(body)
                        .into_iter()
                        .filter(|part| part.kind() == "enum_constant")
                        .filter_map(|part| {
                            part.child_by_field_name("name")
                                .map(|name| self.context.text(name).to_string())
                        })
                        .collect()
                });
                found = constants;
            }
        });
        found
    }

    /// The bytes of a `switch` statement, or false when its shape is not modelled (nothing is added then).
    pub(super) fn switch(&mut self, node: Node<'t>) -> bool {
        let Some(selector) = node
            .child_by_field_name("condition")
            .and_then(|condition| condition.named_child(0))
        else {
            return false;
        };
        let Some(block) = node.child_by_field_name("body") else {
            return false;
        };
        let Some(kind) = self.kind(selector) else { return false };
        let arms = named_children(block);
        let labels: Vec<Node> = arms
            .iter()
            .flat_map(|arm| children(*arm))
            .filter(|part| part.kind() == "switch_label")
            .collect();
        let mut keys = Vec::new();
        let selector_bytes = match &kind {
            Type::Primitive(name) if INT_LIKE.contains(name) => self.expression(selector),
            Type::Class(name, _) if BOXES.contains(&name.as_str()) => self.expression(selector) + 3,
            Type::Class(name, _)
                if self
                    .context
                    .resolver
                    .index
                    .get(name)
                    .is_some_and(|info| info.enum_constants.is_some()) =>
            {
                let map = self.ordinals(node, name).is_none();
                self.expression(selector) + 3 + if map { 4 } else { 0 }
            }
            _ => return false,
        };
        let enumerated = matches!(&kind, Type::Class(name, _) if !BOXES.contains(&name.as_str()));
        for label in &labels {
            for part in children(*label) {
                match part.kind() {
                    "case" | "default" | "," | ":" | "->" | "line_comment" | "block_comment" => {}
                    "identifier" if enumerated => {
                        let Type::Class(name, _) = &kind else { return false };
                        let ordinal = match self.ordinals(node, name) {
                            Some(constants) => constants
                                .iter()
                                .position(|constant| constant == self.context.text(part))
                                .map(|at| at as i64),
                            None => Some(keys.len() as i64 + 1),
                        };
                        let Some(ordinal) = ordinal else { return false };
                        keys.push(ordinal);
                    }
                    _ if enumerated => return false,
                    _ => match self.context.resolver.constant_number(part) {
                        Some(Constant::Int(value)) => keys.push(i64::from(value)),
                        Some(Constant::Char(value)) => keys.push(i64::from(value)),
                        _ => return false,
                    },
                }
            }
        }
        self.add(selector_bytes);
        let count = keys.len() as i64;
        let (low, high) = (
            keys.iter().copied().min().unwrap_or(0),
            keys.iter().copied().max().unwrap_or(0),
        );
        let table = count > 0 && (4 + high - low + 1) + 9 <= (3 + 2 * count) + 3 * count;
        let pad = (4 - (self.pc + 1) % 4) % 4;
        self.add(if table {
            1 + pad + 12 + 4 * (high - low + 1) as usize
        } else {
            1 + pad + 8 + 8 * count as usize
        });
        let last = arms
            .iter()
            .rposition(|arm| matches!(arm.kind(), "switch_block_statement_group" | "switch_rule"));
        for (at, arm) in arms.iter().enumerate() {
            let is_last = Some(at) == last;
            let parts: Vec<Node> = named_children(*arm)
                .into_iter()
                .filter(|part| !matches!(part.kind(), "switch_label" | "line_comment" | "block_comment"))
                .collect();
            if arm.kind() == "switch_rule" {
                for body in &parts {
                    self.statement(*body);
                    if !is_last && completes(*body) {
                        self.add(3);
                    }
                }
            } else {
                for (index, part) in parts.iter().enumerate() {
                    let trailing = is_last
                        && index + 1 == parts.len()
                        && part.kind() == "break_statement"
                        && part.named_child(0).is_none();
                    if !trailing {
                        self.statement(*part);
                    }
                }
            }
        }
        true
    }
}
