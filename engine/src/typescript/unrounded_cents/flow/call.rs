use super::{Flow, Walk, Way};
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, NewExpression, StaticMemberExpression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

const SAME: [&str; 6] = ["Number", "String", "parseFloat", "abs", "max", "min"];

pub fn callee<'b>(expression: &'b Expression<'b>) -> Option<(Option<&'b str>, &'b str)> {
    match expression.without_parentheses() {
        Expression::Identifier(name) => Some((None, name.name.as_str())),
        Expression::StaticMemberExpression(member) => {
            let object = match member.object.without_parentheses() {
                Expression::Identifier(object) => Some(object.name.as_str()),
                _ => Some(""),
            };
            Some((object, member.property.name.as_str()))
        }
        _ => None,
    }
}

fn unwrapped<'b>(expression: &'b Expression<'b>) -> &'b Expression<'b> {
    let expression = expression.without_parentheses();
    let Expression::CallExpression(call) = expression else {
        return expression;
    };
    match callee(&call.callee) {
        Some((None, "String" | "Number")) => call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .map_or(expression, unwrapped),
        Some((Some(_), "toString")) => match &call.callee {
            Expression::StaticMemberExpression(member) => unwrapped(&member.object),
            _ => expression,
        },
        _ => expression,
    }
}

impl<'b> Flow<'_, 'b> {
    pub fn cut(&self, walk: &mut Walk, id: NodeId, way: Way, span: Span, inner: Span) {
        if walk.divided && way != Way::Big {
            return;
        }
        if walk.probing {
            self.up(walk, id);
            return;
        }
        let mut after = Walk {
            probing: true,
            ..Walk::default()
        };
        self.up(&mut after, id);
        walk.add(way, span);
        if let Some(sink) = walk.sinks.last_mut() {
            sink.inner = Some(inner);
            sink.cents = self.goes_to_cents(id);
            sink.paid = after.sinks.iter().any(|found| matches!(found.way, Way::Sent(_)));
        }
    }

    pub fn call(&self, walk: &mut Walk, id: NodeId, call: &'b CallExpression<'b>, here: Span) {
        if call.callee.span().start <= here.start && here.end <= call.callee.span().end {
            return;
        }
        let Some(at) = call
            .arguments
            .iter()
            .position(|argument| argument.span().contains_inclusive(here))
        else {
            return;
        };
        let Some((object, name)) = callee(&call.callee) else {
            return;
        };
        let inner = call.arguments[at]
            .as_expression()
            .map(|argument| unwrapped(argument).span());
        let inner = inner.unwrap_or(here);
        match (object, name) {
            (Some("Math"), "round") => walk.rounded = true,
            (Some("Math"), "floor" | "trunc") => self.cut(walk, id, Way::Down, call.span, inner),
            (Some("Math"), "ceil") => self.cut(walk, id, Way::Up, call.span, inner),
            (Some("_" | "lodash"), "floor") => self.cut(walk, id, Way::Down, call.span, inner),
            (Some("_" | "lodash"), "ceil") => self.cut(walk, id, Way::Up, call.span, inner),
            (None | Some("Number"), "parseInt") if at == 0 => self.cut(walk, id, Way::Down, call.span, inner),
            (None, "BigInt") => self.cut(walk, id, Way::Big, call.span, inner),
            (Some("JSON"), "stringify") => self.up(walk, id),
            (Some("Math") | None, _) if SAME.contains(&name) => self.up(walk, id),
            _ if words(name).iter().any(|word| word.starts_with("round")) => walk.rounded = true,
            (None, "floor") if self.is_lodash(call) => self.cut(walk, id, Way::Down, call.span, inner),
            (None, "ceil") if self.is_lodash(call) => self.cut(walk, id, Way::Up, call.span, inner),
            (None, _) => self.local(walk, id, call, name, at),
            _ => {}
        }
    }

    fn is_lodash(&self, call: &CallExpression<'b>) -> bool {
        let Expression::Identifier(identifier) = call.callee.without_parentheses() else {
            return false;
        };
        let Some(symbol) = self.nodes.symbol(identifier) else {
            return false;
        };
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        std::iter::once(declared)
            .chain(self.nodes.semantic.nodes().ancestor_ids(declared))
            .any(|id| {
                matches!(self.nodes.semantic.nodes().kind(id), AstKind::ImportDeclaration(import)
                if import.source.value.as_str().is_some_and(|source| source.starts_with("lodash")))
            })
    }

    fn local(&self, walk: &mut Walk, id: NodeId, call: &'b CallExpression<'b>, name: &str, at: usize) {
        if self.known.rounds(name) {
            walk.rounded = true;
            return;
        }
        let Expression::Identifier(identifier) = call.callee.without_parentheses() else {
            return;
        };
        let Some(symbol) = self.nodes.symbol(identifier) else {
            return;
        };
        let parameters = match self.nodes.declaration(symbol) {
            AstKind::Function(function) => Some(&function.params),
            AstKind::VariableDeclarator(declarator) => match declarator.init.as_ref() {
                Some(Expression::ArrowFunctionExpression(arrow)) => Some(&arrow.params),
                Some(Expression::FunctionExpression(function)) => Some(&function.params),
                _ => None,
            },
            _ => None,
        };
        let parameter = parameters.and_then(|parameters| parameters.items.get(at));
        let bound = parameter.and_then(|parameter| parameter.pattern.get_binding_identifier());
        if let Some(symbol) = bound.and_then(|bound| bound.symbol_id.get()) {
            let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
            if let Some(function) = self.nodes.function(declared) {
                walk.entered.insert(function, id);
            }
            self.variable(walk, symbol, None);
        }
    }

    pub fn made(&self, walk: &mut Walk, id: NodeId, made: &'b NewExpression<'b>) {
        if matches!(callee(&made.callee), Some((None, "URLSearchParams"))) {
            self.up(walk, id);
        }
    }

    pub fn member(&self, walk: &mut Walk, id: NodeId, member: &'b StaticMemberExpression<'b>) {
        match member.property.name.as_str() {
            "toFixed" | "toPrecision" => walk.rounded = true,
            "toString" | "valueOf" => {
                let (call, kind) = self.nodes.above(id);
                if matches!(kind, AstKind::CallExpression(_)) {
                    self.up(walk, call);
                }
            }
            _ => {}
        }
    }
}
