//! Where a function looks up the variable whose name it is given: `required('NEXT_PUBLIC_API')`.
use super::super::apps::Bundler;
use super::super::names::is_public;
use super::guards::is_server_only;
use super::live::{Asked, Found, Live, Want};
use super::module::{Module, literal};
use super::reads::{Kind, is_written};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, ForStatementLeft, FormalParameters};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;

const PER_ELEMENT: [&str; 8] = ["every", "filter", "find", "flatMap", "forEach", "map", "reduce", "some"];

pub fn bound(pattern: &BindingPattern) -> Option<SymbolId> {
    match pattern {
        BindingPattern::AssignmentPattern(with_default) => with_default.left.get_binding_identifier(),
        other => other.get_binding_identifier(),
    }?
    .symbol_id
    .get()
}

/// The parameter that receives an argument, or the rest parameter that collects it.
pub fn parameter(params: &FormalParameters, argument: usize) -> Option<SymbolId> {
    match params.items.get(argument) {
        Some(each) => bound(&each.pattern),
        None => bound(&params.rest.as_ref()?.rest.argument),
    }
}

pub fn uses(module: &Module, symbol: SymbolId) -> Vec<NodeId> {
    module.semantic.scoping().get_resolved_references(symbol).map(|each| each.node_id()).collect()
}

/// The variable that holds each entry in turn when a list with the name is walked.
pub fn element(module: &Module, mut id: NodeId) -> Option<SymbolId> {
    loop {
        let start = module.semantic.nodes().kind(id).span().start;
        let (above, kind) = module.above(id);
        match kind {
            AstKind::SpreadElement(_) | AstKind::ArrayExpression(_) => id = above,
            AstKind::ForOfStatement(each) if each.right.span().start == start => {
                let ForStatementLeft::VariableDeclaration(declared) = &each.left else { return None };
                return bound(&declared.declarations.first()?.id);
            }
            AstKind::StaticMemberExpression(member) if PER_ELEMENT.contains(&member.property.name.as_str()) => {
                let AstKind::CallExpression(call) = module.above(above).1 else { return None };
                let position = usize::from(member.property.name == "reduce");
                return match call.arguments.first()?.as_expression()?.get_inner_expression() {
                    Expression::ArrowFunctionExpression(arrow) => parameter(&arrow.params, position),
                    Expression::FunctionExpression(function) => parameter(&function.params, position),
                    _ => None,
                };
            }
            _ => return None,
        }
    }
}

impl<'b> Live<'_, 'b> {
    /// One place where a variable's name is used: as a key of the environment, or handed to the next function.
    pub fn looked_up(&mut self, id: NodeId, asked: &Asked) {
        let (above, kind) = self.module.above(id);
        match kind {
            AstKind::ComputedMemberExpression(member) if self.module.is_env(&member.object) => {
                if self.has_another_way(above, &asked.name) {
                    return;
                }
                self.found.push(Found {
                    file: asked.file.clone(),
                    place: asked.place,
                    kind: Kind::Computed(asked.name.clone()),
                });
            }
            AstKind::CallExpression(call) => {
                let start = self.module.semantic.nodes().kind(id).span().start;
                let argument = call.arguments.iter().position(|argument| argument.span().start == start);
                if let Some(argument) = argument {
                    self.ask(call, Asked { argument, ..asked.clone() });
                }
            }
            _ => {}
        }
    }

    /// The helper gives the browser the value itself: it spells the variable out, looks at `window`, or reads the
    /// environment only when something else came up empty.
    fn has_another_way(&self, read: NodeId, name: &str) -> bool {
        let nodes = self.module.semantic.nodes();
        let span = nodes.kind(read).span();
        let mut around = nodes.ancestors(read).map(|above| above.kind());
        let second = around.clone().any(|above| {
            matches!(above, AstKind::LogicalExpression(logical)
                if logical.operator != LogicalOperator::And && logical.right.span().contains_inclusive(span))
        });
        let function = around.find_map(|above| match above {
            AstKind::Function(function) => Some(function.span),
            AstKind::ArrowFunctionExpression(arrow) => Some(arrow.span),
            _ => None,
        });
        let itself = function.is_some_and(|function| {
            let named = self.module.within(function).filter_map(|(_, kind)| match kind {
                AstKind::IdentifierReference(identifier) => self.module.initializer(identifier).map(|init| init.span()),
                _ => None,
            });
            std::iter::once(function).chain(named).any(|span| self.serves_browser(span, name))
        });
        second || itself || is_written(self.module, read)
    }

    fn serves_browser(&self, code: Span, name: &str) -> bool {
        let text = &self.module.parsed.text[code.start as usize..code.end as usize];
        let spelled = text.match_indices(&format!("env.{name}")).any(|(at, found)| {
            !text[at + found.len()..].starts_with(|next: char| next.is_ascii_alphanumeric() || next == '_')
        });
        spelled || text.contains("window") || text.contains("globalThis")
    }

    /// Follows the called function, which gets the name of a variable.
    fn ask(&mut self, call: &CallExpression<'b>, asked: Asked) {
        let mut members = Vec::new();
        let mut callee = call.callee.get_inner_expression();
        while let Expression::StaticMemberExpression(member) = callee {
            members.insert(0, member.property.name.to_string());
            callee = member.object.get_inner_expression();
        }
        let Expression::Identifier(identifier) = callee else { return };
        if let Some(symbol) = self.module.symbol(identifier) {
            self.symbol(symbol, &Want { name: None, members, asked: Some(asked) });
        }
    }

    /// Follows a call that hands over the name of a public variable.
    pub fn call(&mut self, id: NodeId, call: &'b CallExpression<'b>) {
        if self.app.bundler != Bundler::Next || self.app.is_unreadable {
            return;
        }
        for (argument, given) in call.arguments.iter().enumerate() {
            let name = given.as_expression().and_then(literal).filter(|name| is_public(name));
            let Some(name) = name.filter(|_| !is_server_only(self.module, id)) else { continue };
            let place = self.module.place(call.span);
            self.ask(call, Asked { file: self.module.parsed.path.to_string(), place, name, argument });
        }
    }
}
