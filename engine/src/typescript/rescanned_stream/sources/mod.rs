//! What the names of a file stand for: places that hold text, and the chunks of a stream with where they come from.
mod chunk;
mod functions;
mod index;
mod origin;
mod syntax;

use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression, IdentifierReference, PrivateFieldExpression, StaticMemberExpression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

pub use chunk::Chunk;
pub use origin::Origin;
pub use syntax::{argument, method, separator};

/// A variable, or a member of one or of `this`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Place {
    pub symbol: Option<SymbolId>,
    /// The class that `this` stands for.
    owner: u32,
    pub path: String,
}

pub struct Sources<'b> {
    pub nodes: &'b Nodes<'b>,
    pub index: index::Index<'b>,
}

impl Place {
    pub fn of(symbol: SymbolId) -> Place {
        Place {
            symbol: Some(symbol),
            owner: 0,
            path: String::new(),
        }
    }

    pub fn with(&self, member: &str) -> Place {
        let path = if self.path.is_empty() {
            member.to_string()
        } else {
            format!("{}.{member}", self.path)
        };
        Place { path, ..self.clone() }
    }
}

impl<'b> Sources<'b> {
    pub fn of(nodes: &'b Nodes<'b>) -> Sources<'b> {
        let mut sources = Sources {
            nodes,
            index: index::Index::of(nodes),
        };
        sources.link();
        sources
    }

    pub fn named(&self, name: &IdentifierReference) -> Option<Place> {
        let symbol = self.nodes.symbol(name)?;
        Some(Place {
            symbol: Some(symbol),
            owner: 0,
            path: String::new(),
        })
    }

    pub fn member(&self, member: &StaticMemberExpression) -> Option<Place> {
        let property = member.property.name.as_str();
        match member.object.get_inner_expression() {
            Expression::ThisExpression(this) => {
                let owner = self.class_around(this.span);
                Some(Place {
                    symbol: None,
                    owner,
                    path: property.to_string(),
                })
            }
            object => {
                let mut place = self.place(object)?;
                place.path = if place.path.is_empty() {
                    property.to_string()
                } else {
                    format!("{}.{property}", place.path)
                };
                Some(place)
            }
        }
    }

    /// `this.#name` or `held.#name`.
    pub fn private(&self, member: &PrivateFieldExpression) -> Option<Place> {
        let property = format!("#{}", member.field.name);
        match member.object.get_inner_expression() {
            Expression::ThisExpression(this) => Some(Place {
                symbol: None,
                owner: self.class_around(this.span),
                path: property,
            }),
            object => {
                let mut place = self.place(object)?;
                place.path = format!("{}.{property}", place.path);
                Some(place)
            }
        }
    }

    pub fn target(&self, target: &AssignmentTarget) -> Option<Place> {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(name) => self.named(name),
            AssignmentTarget::StaticMemberExpression(member) => self.member(member),
            AssignmentTarget::PrivateFieldExpression(member) => self.private(member),
            _ => None,
        }
    }

    pub fn place(&self, expression: &Expression) -> Option<Place> {
        match expression.get_inner_expression() {
            Expression::Identifier(name) => self.named(name),
            Expression::StaticMemberExpression(member) => self.member(member),
            Expression::PrivateFieldExpression(member) => self.private(member),
            _ => None,
        }
    }

    /// Where the innermost class around a span starts, or nothing for `this` outside a class.
    fn class_around(&self, span: Span) -> u32 {
        let around = |class: &&Span| class.start <= span.start && span.end <= class.end;
        self.index
            .classes
            .iter()
            .filter(around)
            .map(|class| class.start + 1)
            .max()
            .unwrap_or(0)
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

    /// What a place is set to anywhere in the file, with what it is declared with.
    pub fn values(&self, expression: &Expression) -> Vec<&'b Expression<'b>> {
        let place = self.place(expression);
        let declared = match expression.get_inner_expression() {
            Expression::Identifier(name) => self.nodes.initializer(name),
            other => self.class_member(other).and_then(|member| member.value),
        };
        let set = self
            .index
            .assignments
            .iter()
            .copied()
            .filter_map(|set| (place.is_some() && self.target(&set.left) == place).then_some(&set.right));
        declared.into_iter().chain(set).collect()
    }

    pub fn kind(&self, id: NodeId) -> AstKind<'b> {
        self.nodes.semantic.nodes().kind(id)
    }

    /// The body of the loop that reads chunks around a node, else of the function around it.
    pub fn region(&self, id: NodeId) -> Option<Span> {
        self.nodes
            .semantic
            .nodes()
            .ancestor_ids(id)
            .find_map(|above| match self.kind(above) {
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
