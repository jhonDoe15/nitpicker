//! What the names of a file stand for: places that hold text, and the chunks of a stream with where they come from.
mod chunk;
mod origin;
mod syntax;

use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, IdentifierReference, StaticMemberExpression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

pub use chunk::Chunk;
pub use origin::Origin;
pub use syntax::{argument, method, separator};

/// A variable, or a member of one or of `this`.
#[derive(Clone, PartialEq, Eq)]
pub struct Place {
    pub symbol: Option<SymbolId>,
    /// The class that `this` stands for.
    owner: u32,
    pub path: String,
}

pub struct Sources<'b> {
    pub nodes: &'b Nodes<'b>,
}

impl<'b> Sources<'b> {
    pub fn of(nodes: &'b Nodes<'b>) -> Sources<'b> {
        Sources { nodes }
    }

    pub fn named(&self, name: &IdentifierReference) -> Option<Place> {
        let symbol = self.nodes.symbol(name)?;
        Some(Place { symbol: Some(symbol), owner: 0, path: String::new() })
    }

    pub fn member(&self, member: &StaticMemberExpression) -> Option<Place> {
        let property = member.property.name.as_str();
        match member.object.get_inner_expression() {
            Expression::ThisExpression(this) => {
                let owner = self.class_around(this.span);
                Some(Place { symbol: None, owner, path: property.to_string() })
            }
            object => {
                let mut place = self.place(object)?;
                place.path =
                    if place.path.is_empty() { property.to_string() } else { format!("{}.{property}", place.path) };
                Some(place)
            }
        }
    }

    pub fn place(&self, expression: &Expression) -> Option<Place> {
        match expression.get_inner_expression() {
            Expression::Identifier(name) => self.named(name),
            Expression::StaticMemberExpression(member) => self.member(member),
            _ => None,
        }
    }

    /// Where the innermost class around a span starts, or nothing for `this` outside a class.
    fn class_around(&self, span: Span) -> u32 {
        let classes = self.nodes.semantic.nodes().iter().filter_map(|node| match node.kind() {
            AstKind::Class(class) if class.span.start <= span.start && span.end <= class.span.end => {
                Some(class.span.start + 1)
            }
            _ => None,
        });
        classes.max().unwrap_or(0)
    }

    pub fn declared_in(&self, symbol: SymbolId, region: Span) -> bool {
        let span = self.nodes.semantic.scoping().symbol_span(symbol);
        region.start <= span.start && span.end <= region.end
    }

    /// Whether a variable lives longer than one run of the region: it is declared outside, and a plain one is no
    /// parameter of the function that the region is the body of.
    pub fn outlives(&self, symbol: SymbolId, region: Span, plain: bool) -> bool {
        if self.declared_in(symbol, region) {
            let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
            return !plain && matches!(self.kind(declared), AstKind::FormalParameter(_));
        }
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let nodes = self.nodes.semantic.nodes();
        let parameter = matches!(self.kind(declared), AstKind::FormalParameter(_));
        let of_region = parameter
            && self.region(declared) == Some(region)
            && nodes.parent_node(declared).span().end <= region.start;
        !plain || !of_region
    }

    pub fn kind(&self, id: NodeId) -> AstKind<'b> {
        self.nodes.semantic.nodes().kind(id)
    }

    /// The body of the loop that reads chunks around a node, else of the function around it.
    pub fn region(&self, id: NodeId) -> Option<Span> {
        self.nodes.semantic.nodes().ancestor_ids(id).find_map(|above| match self.kind(above) {
            AstKind::ForOfStatement(each) if each.r#await => Some(each.body.span()),
            AstKind::WhileStatement(each) if self.reads(each.body.span()) => Some(each.body.span()),
            AstKind::ForStatement(each) if self.reads(each.span) => Some(each.body.span()),
            AstKind::Function(function) => function.body.as_ref().map(|body| body.span),
            AstKind::ArrowFunctionExpression(arrow) => Some(arrow.span),
            _ => None,
        })
    }

    fn reads(&self, span: Span) -> bool {
        let text = self.nodes.text(span);
        text.contains("await ") && text.contains(".read(")
    }
}
