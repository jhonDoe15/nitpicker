//! The type the bytecode shows for a value, as SpotBugs' operand stack keeps it: often narrower than the written one.
use super::super::Context;
use super::super::idioms::Compiled;
use crate::engine::source::parent;
use crate::java::flow::cfg::unwrap;
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use std::cell::RefCell;
use std::collections::HashMap;
use tree_sitter::Node;

pub struct Written<'c, 'a> {
    context: &'c Context<'a>,
    method: &'c Compiled<'a>,
    /// The stores already looked at, so that locals stored in each other are read once.
    known: RefCell<HashMap<usize, Option<Type>>>,
}

impl<'c, 'a> Written<'c, 'a> {
    pub fn new(context: &'c Context<'a>, method: &'c Compiled<'a>) -> Self {
        Written {
            context,
            method,
            known: RefCell::default(),
        }
    }

    /// The type of a value: a cast to a wider type is no code, and a local has the type of what was last stored in it.
    /// Where branches meet, what the first one brings counts, unless it is `null`.
    pub fn of(&self, value: Node) -> Option<Type> {
        let value = unwrap(value);
        if let Some(known) = self.known.borrow().get(&value.id()) {
            return known.clone();
        }
        let kind = self.worked_out(value);
        self.known.borrow_mut().insert(value.id(), kind.clone());
        kind
    }

    fn worked_out(&self, value: Node) -> Option<Type> {
        let resolver = self.context.resolver;
        let kind = resolver.type_of(value);
        match value.kind() {
            "cast_expression" => {
                let inner = self.of(value.child_by_field_name("value")?)?;
                let widens = kind
                    .as_ref()
                    .is_some_and(|kind| resolver.index.is_subtype_seen(&inner.name(), &kind.name()));
                if widens { Some(inner) } else { kind }
            }
            "ternary_expression" => self.of(value.child_by_field_name("consequence")?),
            "identifier" => {
                let mut stored = None;
                for (place, given) in stores(self.context, self.method, value) {
                    let first = stored.is_none() || matches!(stored, Some(Some(Type::Null)));
                    if first || encloses(place, value) {
                        stored = Some(self.of(given));
                    }
                }
                stored.unwrap_or(kind)
            }
            _ => kind,
        }
    }
}

/// The stores in a local before a read of it, each with the block it stands in.
fn stores<'t>(context: &Context, method: &Compiled<'t>, read: Node) -> Vec<(Node<'t>, Node<'t>)> {
    let name = context.text(read);
    let mut found = Vec::new();
    for node in method.nodes.iter().filter(|node| node.end_byte() <= read.start_byte()) {
        let (place, given) = match node.kind() {
            "variable_declarator" | "resource" => ("name", "value"),
            "assignment_expression" => ("left", "right"),
            _ => continue,
        };
        let (Some(place), Some(given)) = (node.child_by_field_name(place), node.child_by_field_name(given)) else {
            continue;
        };
        if context.text(place) == name
            && !(place.kind() == "identifier"
                && matches!(context.resolver.binding(read, name), Some(Binding::Field(..))))
        {
            found.push((statement(*node), given));
        }
    }
    found
}

/// What a store is conditional on: the closest branch, loop or block around it.
fn statement(node: Node) -> Node {
    let mut around = node;
    while let Some(up) = parent(around) {
        let branch = matches!(
            up.kind(),
            "if_statement" | "while_statement" | "for_statement" | "enhanced_for_statement" | "ternary_expression"
        );
        if branch
            || matches!(
                up.kind(),
                "block" | "constructor_body" | "switch_block_statement_group" | "lambda_expression"
            )
        {
            return if branch { around } else { up };
        }
        around = up;
    }
    around
}

fn encloses(around: Node, node: Node) -> bool {
    around.kind() == "resource" || (around.start_byte() <= node.start_byte() && node.end_byte() <= around.end_byte())
}
