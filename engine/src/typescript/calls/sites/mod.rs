mod catch;
mod constants;

use super::uses;
use crate::context::calls::{Argument, Call};
use crate::typescript::ParsedFile;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression};
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::{GetSpan, Span};

pub const IMPORTED: char = '\u{0}';

pub struct Site<'s, 'a> {
    pub file: &'s ParsedFile<'a>,
    pub semantic: &'s Semantic<'a>,
    pub relative: &'s str,
    pub test: bool,
}

pub fn is_wrapper(kind: AstKind) -> bool {
    matches!(
        kind,
        AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ChainExpression(_)
    )
}

impl<'a> Site<'_, 'a> {
    pub fn kind(&self, node: NodeId) -> AstKind<'a> {
        self.semantic.nodes().kind(node)
    }

    pub fn up(&self, node: NodeId) -> (NodeId, NodeId) {
        let mut child = node;
        loop {
            let parent = self.semantic.nodes().parent_id(child);
            if parent == child || !is_wrapper(self.kind(parent)) {
                return (child, parent);
            }
            child = parent;
        }
    }

    pub fn line(&self, span: Span) -> usize {
        self.file.lines.line(span.start) as usize
    }

    pub fn symbol(&self, expression: &Expression<'a>) -> Option<SymbolId> {
        let Expression::Identifier(id) = expression.get_inner_expression() else {
            return None;
        };
        self.semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()
    }

    fn derived(&self, expression: &Expression<'a>, others: &[Option<SymbolId>]) -> Option<Argument> {
        let mut current = expression.get_inner_expression();
        let mut path = Vec::new();
        while let Expression::StaticMemberExpression(member) = current {
            path.push(member.property.name.to_string());
            current = member.object.get_inner_expression();
        }
        let root = self.symbol(current)?;
        let from = others.iter().position(|other| *other == Some(root))?;
        path.reverse();
        (!path.is_empty()).then_some(Argument::Derived { from, path })
    }

    fn arguments(&self, call: &CallExpression<'a>) -> Vec<Argument> {
        let symbols: Vec<Option<SymbolId>> = call
            .arguments
            .iter()
            .map(|argument| argument.as_expression().and_then(|value| self.symbol(value)))
            .collect();
        let spread = call
            .arguments
            .iter()
            .position(|argument| argument.as_expression().is_none());
        call.arguments
            .iter()
            .enumerate()
            .map(|(at, argument)| match argument.as_expression() {
                None => Argument::Spread,
                Some(_) if spread.is_some_and(|spread| at > spread) => Argument::Opaque,
                Some(value) => match self.constant(value) {
                    Some(value) => Argument::Constant { value },
                    None => self.derived(value, &symbols).unwrap_or(Argument::Opaque),
                },
            })
            .collect()
    }

    pub fn caller(&self, node: NodeId) -> String {
        for ancestor in self.semantic.nodes().ancestor_ids(node) {
            match self.kind(ancestor) {
                AstKind::Function(function) => {
                    if let Some(id) = &function.id {
                        return id.name.to_string();
                    }
                }
                AstKind::VariableDeclarator(declarator) => {
                    let callable = declarator.init.as_ref().is_some_and(|value| {
                        let value = value.get_inner_expression();
                        matches!(
                            value,
                            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
                        )
                    });
                    if let (true, BindingPattern::BindingIdentifier(id)) = (callable, &declarator.id) {
                        return id.name.to_string();
                    }
                }
                AstKind::MethodDefinition(method) => {
                    let span = method.key.span();
                    return self.file.slice(span.start, span.end).to_string();
                }
                _ => {}
            }
        }
        String::new()
    }

    pub fn call(&self, node: NodeId, call: &CallExpression<'a>) -> Call {
        let (uses, promised, apart) = uses::of(self, node);
        let awaited = matches!(self.kind(self.up(node).1), AstKind::AwaitExpression(_));
        Call {
            file: self.relative.to_string(),
            line: self.line(call.span),
            caller: self.caller(node),
            test: self.test,
            args: self.arguments(call),
            uses,
            catch: promised.or_else(|| self.catch(node)),
            awaited,
            apart,
        }
    }
}
