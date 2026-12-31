//! `?:`, `&&`, `||` and `??`.
use super::fallback;
use crate::typescript::value_flow::machine::{Machine, Rules};
use crate::typescript::value_flow::{Shape, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{ConditionalExpression, Expression, IdentifierReference, LogicalExpression, LogicalOperator};
use oxc_span::GetSpan;
use oxc_syntax::operator::BinaryOperator;

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub(super) fn logical(&mut self, logical: &'a LogicalExpression<'a>) -> Value<'a> {
        let left = self.evaluate(&logical.left);
        let right = self.evaluate(&logical.right);
        let decided = self.rules.decided(&[&left, &right]);
        let found = match logical.operator {
            LogicalOperator::And => right,
            _ => fallback(left, &right),
        };
        if decided.origins.is_empty() {
            found
        } else {
            found.with(&decided)
        }
    }

    /// The answer of a comparison of two texts that the code has written out.
    pub(crate) fn known(&mut self, test: &'a Expression<'a>) -> Option<bool> {
        let Expression::BinaryExpression(binary) = test.get_inner_expression() else {
            return None;
        };
        let equal = match binary.operator {
            BinaryOperator::StrictEquality | BinaryOperator::Equality => true,
            BinaryOperator::StrictInequality | BinaryOperator::Inequality => false,
            _ => return None,
        };
        let left = self.written_out(&binary.left)?;
        let right = self.written_out(&binary.right)?;
        Some((left == right) == equal)
    }

    fn written_out(&mut self, side: &'a Expression<'a>) -> Option<String> {
        match side {
            Expression::StringLiteral(_) => {}
            Expression::Identifier(identifier) if self.stays(identifier) => {}
            _ => return None,
        }
        match self.evaluate(side).shape {
            Shape::Literal(text) if !text.contains("{}") => Some(text.to_string()),
            _ => None,
        }
    }

    /// A parameter or a `const` text that nothing writes again, so no other branch changed it.
    fn stays(&self, identifier: &IdentifierReference) -> bool {
        let source = &self.project.modules[self.module];
        let scoping = source.semantic.scoping();
        let reference = identifier.reference_id.get();
        let Some(symbol) = reference.and_then(|id| scoping.get_reference(id).symbol_id()) else {
            return false;
        };
        if scoping
            .get_resolved_references(symbol)
            .any(oxc_semantic::Reference::is_write)
        {
            return false;
        }
        let nodes = source.semantic.nodes();
        match nodes.kind(scoping.symbol_declaration(symbol)) {
            AstKind::FormalParameter(_) => true,
            AstKind::VariableDeclarator(one) => {
                let parent = nodes.parent_kind(scoping.symbol_declaration(symbol));
                let constant = matches!(parent, AstKind::VariableDeclaration(of) if of.kind.is_const());
                constant && matches!(one.init, Some(Expression::StringLiteral(_)))
            }
            _ => false,
        }
    }

    pub(super) fn conditional(&mut self, found: &'a ConditionalExpression<'a>) -> Value<'a> {
        let test = self.evaluate(&found.test);
        let written = self.text(found.test.span());
        if self.text(found.consequent.span()) != written {
            self.rules.condition(&test, written, None);
        }
        self.rules.open();
        let then = self.evaluate(&found.consequent);
        self.rules.close(false);
        let other = self.evaluate(&found.alternate);
        self.rules.close(false);
        self.rules.merge();
        then.either(other)
    }
}
