//! The nodes that are asked for again and again, listed once, and the answers that would otherwise be worked out twice.
use super::Origin;
use super::functions::{Listener, Member};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentExpression, BinaryExpression, CallExpression, IfStatement};
use oxc_semantic::NodeId;
use oxc_span::Span;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
pub struct Index<'b> {
    pub calls: Vec<&'b CallExpression<'b>>,
    pub comparisons: Vec<&'b BinaryExpression<'b>>,
    pub branches: Vec<&'b IfStatement<'b>>,
    pub assignments: Vec<&'b AssignmentExpression<'b>>,
    pub classes: Vec<Span>,
    pub functions: HashMap<Span, NodeId>,
    pub members: HashMap<(u32, String), Member<'b>>,
    pub listeners: HashMap<NodeId, Vec<Listener<'b>>>,
    /// The calls of each function of the file.
    pub calls_to: HashMap<NodeId, Vec<&'b CallExpression<'b>>>,
    /// What a function is handed at a position, `None` while it is being looked for.
    pub handed: RefCell<HashMap<(NodeId, usize), Option<Origin>>>,
}

impl<'b> Index<'b> {
    pub fn of(nodes: &Nodes<'b>) -> Index<'b> {
        let mut index = Index::default();
        for node in nodes.semantic.nodes().iter() {
            match node.kind() {
                AstKind::CallExpression(call) => index.calls.push(call),
                AstKind::BinaryExpression(compare) => index.comparisons.push(compare),
                AstKind::IfStatement(branch) => index.branches.push(branch),
                AstKind::AssignmentExpression(set) => index.assignments.push(set),
                AstKind::Class(class) => index.classes.push(class.span),
                _ => {}
            }
        }
        index
    }
}
