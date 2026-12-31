//! Which local variables hold the value of an unset field, for `unset_reads`: a store in a part of the code that may
//! be skipped counts only inside that part, unless the other arm of the `if` leaves the method or stores the same
//! field.
use super::super::Context;
use super::super::assign::reach::completes;
use super::settle::Key;
use std::collections::HashMap;
use std::ops::Range;
use tree_sitter::Node;

struct Value {
    key: Key,
    within: Option<Range<usize>>,
}

#[derive(Default)]
pub struct Held {
    locals: HashMap<String, Value>,
}

fn is_field(parent: Node, name: &str, node: Node) -> bool {
    parent
        .child_by_field_name(name)
        .is_some_and(|part| part.id() == node.id())
}

impl Held {
    /// The innermost part of the code around `store` that may be skipped on the way to what follows it.
    fn skippable(&self, context: &Context, store: Node, local: &str, key: &Key) -> Option<Range<usize>> {
        let mut node = store;
        while let Some(parent) = node.parent() {
            let is = |name: &str| is_field(parent, name, node);
            let skipped = match parent.kind() {
                "if_statement" if is("consequence") => parent
                    .child_by_field_name("alternative")
                    .is_none_or(|other| completes(context, other)),
                "if_statement" if is("alternative") => parent.child_by_field_name("consequence").is_some_and(|other| {
                    let both = self.locals.get(local).is_some_and(|held| {
                        held.key == *key && held.within.as_ref().is_some_and(|part| *part == other.byte_range())
                    });
                    !both && completes(context, other)
                }),
                "while_statement" | "for_statement" | "enhanced_for_statement" => is("body"),
                "ternary_expression" => !is("condition"),
                "binary_expression" => {
                    let operator = parent.child_by_field_name("operator").map(|part| part.kind());
                    is("right") && matches!(operator, Some("&&" | "||"))
                }
                "switch_block" | "catch_clause" => true,
                "method_declaration" | "constructor_declaration" | "class_body" | "lambda_expression" => return None,
                _ => false,
            };
            if skipped {
                return Some(node.byte_range());
            }
            node = parent;
        }
        None
    }

    pub fn store(&mut self, context: &Context, store: Node, local: String, key: Option<Key>) {
        let Some(key) = key else {
            self.locals.remove(&local);
            return;
        };
        let within = self.skippable(context, store, &local, &key);
        self.locals.insert(local, Value { key, within });
    }

    /// The field whose value the local variable read at `node` holds.
    pub fn read(&self, node: Node, local: &str) -> Option<&Key> {
        let held = self.locals.get(local)?;
        let inside = held
            .within
            .as_ref()
            .is_none_or(|part| part.contains(&node.start_byte()));
        inside.then_some(&held.key)
    }
}
