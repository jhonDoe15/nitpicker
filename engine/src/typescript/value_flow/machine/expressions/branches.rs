//! `?:`, `&&`, `||` and `??`.
use super::fallback;
use crate::typescript::value_flow::Value;
use crate::typescript::value_flow::machine::{Machine, Rules};
use oxc_ast::ast::{ConditionalExpression, LogicalExpression, LogicalOperator};
use oxc_span::GetSpan;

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

    pub(super) fn conditional(&mut self, found: &'a ConditionalExpression<'a>) -> Value<'a> {
        let test = self.evaluate(&found.test);
        let written = self.text(found.test.span());
        self.rules.condition(&test, written, None);
        self.rules.open();
        let then = self.evaluate(&found.consequent);
        self.rules.close(false);
        let other = self.evaluate(&found.alternate);
        self.rules.close(false);
        self.rules.merge();
        then.either(other)
    }
}
