//! Where a value read from JSON is given a declared type.
pub mod clients;
pub mod raw;
pub mod setters;
pub mod sites;
mod wrappers;

use crate::typescript::lossy_json::project::File;
use crate::typescript::lossy_json::types::Lost;
use oxc_ast::ast::{BindingPattern, CallExpression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::Span;
use raw::Raw;

/// Where the value goes from the place that gave it its type.
pub enum Start<'b> {
    Node(NodeId),
    Pattern(&'b BindingPattern<'b>),
    Binding(SymbolId),
    Result(NodeId),
    Argument(NodeId, &'b CallExpression<'b>, usize),
    /// Handed to a component under the name of a prop.
    Prop(&'b str, &'b str),
    Gone,
    Nowhere,
}

/// A JSON value and what the type the code gives it says is lost.
pub struct Read<'b> {
    pub at: Span,
    /// Where the value stands, for the name of what it is in.
    pub node: NodeId,
    pub written: String,
    pub lost: Vec<Lost>,
    /// How many leading members of each path the message leaves out: what a client or a wrapper puts around.
    pub around: usize,
    pub raw: Raw,
    pub start: Start<'b>,
    /// The variable that held the value where it got its type.
    pub held: Option<SymbolId>,
    /// Flattened through JSON to cross from the server to a component.
    pub flattened: bool,
}

pub fn all<'b>(file: &File<'b>) -> Vec<Read<'b>> {
    let nodes = file.nodes.within(file.module.program.span);
    nodes.filter_map(|(id, kind)| sites::read(file, id, kind)).collect()
}
