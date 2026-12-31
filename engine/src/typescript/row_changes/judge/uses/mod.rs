//! What happens to a row after it was given a value: whether anything reads it, and whether the row is sent or saved.
mod follow;
mod reading;

use super::Judge;
use crate::typescript::row_changes::values::syntax::bare;
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
pub use reading::Reading;
use std::collections::HashSet;

const OVER: [&str; 9] = [
    "forEach", "map", "filter", "find", "some", "every", "flatMap", "sort", "toSorted",
];

#[derive(Default)]
pub struct Seen {
    /// The whole row is sent, turned into JSON, copied or saved.
    pub used: bool,
    pub saved: bool,
}

pub(super) struct Walk<'f> {
    pub file: usize,
    pub field: &'f str,
    /// The change itself: what it reads, it reads before the value is there.
    pub write: Span,
    pub holders: Vec<SymbolId>,
    pub known: HashSet<SymbolId>,
    pub seen: Seen,
}

impl Walk<'_> {
    pub fn hold(&mut self, symbol: Option<SymbolId>) {
        if let Some(symbol) = symbol
            && self.known.insert(symbol)
        {
            self.holders.push(symbol);
        }
    }
}

impl<'a> Judge<'_, '_, 'a> {
    /// What becomes of the row in `held` after it was given `field`, or nothing if something may read the value.
    pub fn lost(&mut self, file: usize, held: &'a Expression<'a>, field: &str, write: Span) -> Option<Seen> {
        let mut walk = Walk {
            file,
            field,
            write,
            holders: Vec::new(),
            known: HashSet::new(),
            seen: Seen::default(),
        };
        let mut base = held;
        loop {
            base = match base {
                Expression::StaticMemberExpression(member) => bare(&member.object),
                Expression::ComputedMemberExpression(member) => bare(&member.object),
                _ => break,
            };
        }
        let nodes = &self.flow.project.files[file].nodes;
        match base {
            Expression::Identifier(name) => walk.hold(nodes.symbol(name)),
            Expression::ThisExpression(this) => {
                let function = nodes.function(this.node_id.get())?;
                let region = self.flow.project.files[file].kind(function).span();
                let uses: Vec<NodeId> = nodes
                    .within(region)
                    .filter(|(_, kind)| matches!(kind, AstKind::ThisExpression(_)))
                    .map(|(id, _)| id)
                    .collect();
                for use_at in uses {
                    if !self.follow(&mut walk, use_at) {
                        return None;
                    }
                }
            }
            _ => return None,
        }
        while let Some(symbol) = walk.holders.pop() {
            self.list_of(&mut walk, symbol);
            let uses: Vec<NodeId> = self.flow.project.files[file].nodes.uses(symbol).collect();
            for use_at in uses {
                if !self.follow(&mut walk, use_at) {
                    return None;
                }
            }
        }
        Some(walk.seen)
    }

    /// A name that stands for the items of a list brings the list with it.
    fn list_of(&mut self, walk: &mut Walk, symbol: SymbolId) {
        let nodes = &self.flow.project.files[walk.file].nodes;
        let declaration = nodes.semantic.scoping().symbol_declaration(symbol);
        let parent = nodes.semantic.nodes().parent_node(declaration);
        let list = match nodes.semantic.nodes().kind(declaration) {
            AstKind::VariableDeclarator(_) => match nodes.semantic.nodes().parent_node(parent.id()).kind() {
                AstKind::ForOfStatement(each) => Some(&each.right),
                _ => None,
            },
            AstKind::FormalParameter(_) => {
                let function = nodes.semantic.nodes().parent_node(parent.id());
                match nodes.above(function.id()).1 {
                    AstKind::CallExpression(call) => match &call.callee {
                        Expression::StaticMemberExpression(member) if OVER.contains(&member.property.name.as_str()) => {
                            Some(&member.object)
                        }
                        _ => None,
                    },
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(Expression::Identifier(list)) = list.map(bare) {
            walk.hold(nodes.symbol(list));
        }
    }
}
