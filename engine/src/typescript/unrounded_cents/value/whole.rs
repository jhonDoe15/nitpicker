use super::Values;
use crate::typescript::support::words::words;
use crate::typescript::unrounded_cents::known::client::callee;
use crate::typescript::unrounded_cents::product::Product;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::BinaryOperator;

const APART: [&str; 3] = ["cents", "fraction", "cent"];

impl<'b> Values<'_, 'b> {
    pub fn is_checked(&self, product: &Product<'b>) -> bool {
        let outermost = self.nodes.semantic.nodes().ancestor_ids(product.id).filter(|id| {
            let kind = self.nodes.semantic.nodes().kind(*id);
            matches!(kind, AstKind::Function(_) | AstKind::ArrowFunctionExpression(_))
        });
        let Some(region) = outermost.last() else { return false };
        let region = self.nodes.semantic.nodes().kind(region).span();
        let mut texts: Vec<&str> = product
            .factors
            .iter()
            .map(|factor| self.nodes.text(factor.span()))
            .collect();
        if let (_, AstKind::VariableDeclarator(declarator)) = self.nodes.above(product.id) {
            texts.extend(declarator.id.get_binding_identifier().map(|name| name.name.as_str()));
        }
        self.nodes.within(region).any(|(_, kind)| {
            if let AstKind::BinaryExpression(rest) = kind
                && rest.operator == BinaryOperator::Remainder
                && matches!(rest.right.without_parentheses(), Expression::NumericLiteral(one) if one.value == 1.0)
            {
                return texts.contains(&self.nodes.text(rest.left.span()));
            }
            let AstKind::CallExpression(call) = kind else {
                return false;
            };
            let checks = callee(&call.callee)
                .is_some_and(|(_, name)| words(name).iter().any(|word| word == "integer" || word == "whole"));
            checks
                && call
                    .arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .is_some_and(|argument| texts.contains(&self.nodes.text(argument.span())))
        })
    }

    pub fn has_cents_beside(&self, product: &Product<'b>) -> bool {
        let (_, above) = self.nodes.above(product.id);
        let AstKind::BinaryExpression(sum) = above else {
            return false;
        };
        if sum.operator != BinaryOperator::Addition {
            return false;
        }
        let is_left = sum.left.span().contains_inclusive(product.span);
        let other = if is_left { &sum.right } else { &sum.left };
        if self.leaf(other).is_some_and(|(name, _)| APART.contains(&name.as_str())) {
            return true;
        }
        let beside = self.leaf(other).and_then(|(_, source)| source);
        let own = product
            .factors
            .first()
            .and_then(|factor| self.leaf(factor))
            .and_then(|(_, source)| source);
        beside.is_some() && beside == own
    }

    fn leaf(&self, expression: &'b Expression<'b>) -> Option<(String, Option<Span>)> {
        match expression.get_inner_expression() {
            Expression::CallExpression(call) => match callee(&call.callee) {
                Some((None, "Number" | "parseInt")) => self.leaf(call.arguments.first()?.as_expression()?),
                Some((Some(_), "padEnd" | "padStart" | "slice")) => match &call.callee {
                    Expression::StaticMemberExpression(member) => self.leaf(&member.object),
                    _ => None,
                },
                _ => None,
            },
            Expression::Identifier(name) => {
                let symbol = self.nodes.symbol(name);
                let declarator = symbol.and_then(|symbol| self.nodes.declarator(symbol));
                let source = declarator.filter(|found| found.id.get_binding_identifier().is_none());
                Some((name.name.to_string(), source.map(|found| found.span)))
            }
            Expression::StaticMemberExpression(member) => Some((member.property.name.to_string(), None)),
            Expression::ComputedMemberExpression(member) => {
                let Expression::Identifier(object) = member.object.without_parentheses() else {
                    return None;
                };
                let symbol = self.nodes.symbol(object)?;
                let found: NodeId = self.nodes.semantic.scoping().symbol_declaration(symbol);
                Some((String::new(), Some(self.nodes.semantic.nodes().kind(found).span())))
            }
            _ => None,
        }
    }
}
