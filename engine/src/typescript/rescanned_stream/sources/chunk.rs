//! Whether an expression is a chunk that just arrived: a parameter, a `for await` variable or what `read()` gave.
use super::{Origin, Sources};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const MAX_DEPTH: usize = 4;

#[derive(Clone, Copy)]
pub struct Chunk {
    pub symbol: SymbolId,
    /// Where the stream is from, when the file shows it.
    pub origin: Option<Origin>,
}

impl<'b> Sources<'b> {
    pub fn chunk(&self, expression: &'b Expression<'b>) -> Option<Chunk> {
        self.chunk_within(expression, 0)
    }

    pub(super) fn chunk_within(&self, expression: &'b Expression<'b>, depth: usize) -> Option<Chunk> {
        if depth > MAX_DEPTH {
            return None;
        }
        let next = |inner: &'b Expression<'b>| self.chunk_within(inner, depth + 1);
        match expression.get_inner_expression() {
            Expression::Identifier(name) => self.named_chunk(name, depth),
            Expression::StaticMemberExpression(member) => next(&member.object),
            Expression::AwaitExpression(wait) => next(&wait.argument),
            Expression::ConditionalExpression(either) => next(&either.consequent).or_else(|| next(&either.alternate)),
            Expression::LogicalExpression(either) => next(&either.left).or_else(|| next(&either.right)),
            Expression::TemplateLiteral(template) => template.expressions.iter().find_map(next),
            Expression::CallExpression(call) => self.converted(call, depth),
            _ => None,
        }
    }

    /// `chunk.toString()`, `String(chunk)`, `decoder.decode(chunk)` and `chunk.slice(..)`.
    fn converted(&self, call: &'b CallExpression<'b>, depth: usize) -> Option<Chunk> {
        let first = call.arguments.first().and_then(Argument::as_expression);
        match call.callee.get_inner_expression() {
            Expression::Identifier(name) if name.name == "String" => self.chunk_within(first?, depth + 1),
            Expression::StaticMemberExpression(member) => match member.property.name.as_str() {
                "decode" => self.chunk_within(first?, depth + 1),
                "write" if self.is_decoder(&member.object) => self.chunk_within(first?, depth + 1),
                "toString" | "slice" | "subarray" | "substring" => self.chunk_within(&member.object, depth + 1),
                _ => None,
            },
            _ => None,
        }
    }

    fn is_decoder(&self, expression: &'b Expression<'b>) -> bool {
        self.values(expression).into_iter().any(|value| {
            let Expression::NewExpression(made) = value.get_inner_expression() else {
                return false;
            };
            self.called(&made.callee) == Some(("string_decoder", "StringDecoder"))
        })
    }

    fn named_chunk(&self, name: &IdentifierReference, depth: usize) -> Option<Chunk> {
        let symbol = self.nodes.symbol(name)?;
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let nodes = self.nodes.semantic.nodes();
        for above in [declared].into_iter().chain(nodes.ancestor_ids(declared)).take(6) {
            match self.kind(above) {
                AstKind::FormalParameter(parameter) => {
                    let (function, position) = self.parameter(above, parameter.span.start)?;
                    return Some(Chunk {
                        symbol,
                        origin: self.handed_origin(function, position, depth),
                    });
                }
                AstKind::VariableDeclarator(declarator) => {
                    if let AstKind::ForOfStatement(each) = nodes.parent_kind(nodes.parent_node(above).id()) {
                        return each.r#await.then(|| Chunk {
                            symbol,
                            origin: self.origin(&each.right),
                        });
                    }
                    if let AstKind::ForOfStatement(each) = nodes.parent_kind(above) {
                        return each.r#await.then(|| Chunk {
                            symbol,
                            origin: self.origin(&each.right),
                        });
                    }
                    let init = declarator.init.as_ref()?;
                    if self.nodes.text(init.span()).contains(".read(") {
                        return Some(Chunk { symbol, origin: None });
                    }
                    return self.chunk_within(init, depth + 1);
                }
                AstKind::BindingProperty(_) | AstKind::ObjectPattern(_) | AstKind::BindingIdentifier(_) => {}
                _ => return None,
            }
        }
        None
    }

    /// The function a parameter belongs to, and where it stands in the list.
    fn parameter(&self, id: NodeId, start: u32) -> Option<(NodeId, usize)> {
        let nodes = self.nodes.semantic.nodes();
        let list = nodes.parent_node(id);
        let AstKind::FormalParameters(parameters) = list.kind() else {
            return None;
        };
        let position = parameters.items.iter().position(|each| each.span.start == start)?;
        Some((nodes.parent_node(list.id()).id(), position))
    }
}
