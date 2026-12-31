//! The local variables of a block.
use super::Lookup;
use crate::engine::source::parent;
use crate::java::fields::Fields;
use crate::java::helpers::has_modifier;
use crate::java::types::constant::{Constant, cast};
use crate::java::types::expr::Binding;
use crate::java::types::scope::Resolver;
use std::rc::Rc;
use tree_sitter::Node;

impl<'a> Resolver<'a> {
    /// The local variables a block declares directly: name, where the declarator ends, and the places of the
    /// statement in the block and of the declarator in the statement. Kept per block, first declaration first.
    pub(in crate::java::types::expr) fn locals_of(&self, block: Node) -> Rc<Vec<(String, usize, u32, u32)>> {
        if let Some(known) = self.locals.borrow().get(&block.id()) {
            return known.clone();
        }
        let mut declared = Vec::new();
        let mut cursor = block.walk();
        for (place, statement) in block.children(&mut cursor).enumerate() {
            if statement.kind() != "local_variable_declaration" {
                continue;
            }
            let mut inner = statement.walk();
            for (at, declarator) in statement.children(&mut inner).enumerate() {
                if declarator.kind() != "variable_declarator" {
                    continue;
                }
                if let Some(name) = declarator.field("name") {
                    declared.push((
                        self.file.text_of(name).to_string(),
                        declarator.end_byte(),
                        place as u32,
                        at as u32,
                    ));
                }
            }
        }
        let declared = Rc::new(declared);
        self.locals.borrow_mut().insert(block.id(), declared.clone());
        declared
    }

    /// The statement and the declarator of a local variable that `block` declares before the use.
    fn local_in<'t>(&self, block: Node<'t>, usage: Node, name: &str) -> Option<(Node<'t>, Node<'t>)> {
        let declared = self.locals_of(block);
        let (_, _, statement, declarator) = declared
            .iter()
            .find(|local| local.0 == name)
            .filter(|local| local.1 <= usage.start_byte())?;
        let statement = block.child(*statement)?;
        Some((statement, statement.child(*declarator)?))
    }

    pub(super) fn block_local(&self, block: Node, lookup: &Lookup) -> Option<Binding<'a>> {
        // A switch group also sees the locals of the groups before it; no other block sees those of a sibling.
        let is_group = block.kind() == "switch_block_statement_group";
        let first = is_group.then(|| block.prev_named_sibling()).flatten();
        let earlier =
            std::iter::successors(first, Node::prev_named_sibling).take_while(|group| group.kind() == block.kind());
        let (statement, declarator) = std::iter::once(block)
            .chain(earlier)
            .find_map(|holder| self.local_in(holder, lookup.usage, lookup.name))?;
        Some(Binding::Local(self.local_type(statement, Some(declarator))))
    }

    /// The initializer of a `final` local.
    pub fn final_local(&self, usage: Node<'a>) -> Option<Node<'a>> {
        let name = self.file.text_of(usage);
        let (statement, declarator) = std::iter::successors(parent(usage), |node| parent(*node))
            .filter(|node| {
                matches!(
                    node.kind(),
                    "block" | "constructor_body" | "switch_block_statement_group"
                )
            })
            .find_map(|block| self.local_in(block, usage, name))?;
        declarator.field("value").filter(|_| has_modifier(statement, "final"))
    }

    /// The value of a `final` local with a primitive type and a constant initializer (JLS 4.12.4), converted to
    /// the declared type so `final byte k = 5` stays a `byte`-typed constant.
    pub(in crate::java::types::expr) fn local_constant(&self, usage: Node) -> Option<Constant> {
        let name = self.file.text_of(usage);
        let (statement, declarator) = std::iter::successors(parent(usage), |node| parent(*node))
            .filter(|node| {
                matches!(
                    node.kind(),
                    "block" | "constructor_body" | "switch_block_statement_group"
                )
            })
            .find_map(|block| self.local_in(block, usage, name))?;
        if !has_modifier(statement, "final") {
            return None;
        }
        if let Some(known) = self.numbers.borrow().get(&declarator.id()) {
            return *known;
        }
        self.numbers.borrow_mut().insert(declarator.id(), None);
        let written = self.file.text_of(statement.field("type")?);
        let value = declarator.field("value").and_then(|value| self.constant_number(value));
        let value = if self.inferred_local(written) {
            value
        } else {
            value.and_then(|value| cast(written, value))
        };
        self.numbers.borrow_mut().insert(declarator.id(), value);
        value
    }
}
