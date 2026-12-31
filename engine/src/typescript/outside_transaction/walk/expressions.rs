use super::Walk;
use oxc_ast::ast::{Argument, ArrayExpressionElement, ChainElement, Expression, ObjectPropertyKind, UnaryOperator};

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(super) fn expression(&mut self, expression: &'a Expression<'a>, runs: bool) {
        if !self.step() {
            return;
        }
        let inner = expression.get_inner_expression();
        match inner {
            Expression::AwaitExpression(found) => self.expression(&found.argument, true),
            Expression::CallExpression(call) => self.call(inner, call, runs),
            Expression::ChainExpression(found) => {
                if let ChainElement::CallExpression(call) = &found.expression {
                    self.call(inner, call, runs);
                }
            }
            Expression::TaggedTemplateExpression(found) => {
                self.query(inner, runs, None);
                found
                    .quasi
                    .expressions
                    .iter()
                    .for_each(|hole| self.expression(hole, false));
            }
            Expression::Identifier(id) if runs => self.deferred(id),
            Expression::ConditionalExpression(found) => {
                self.expression(&found.test, false);
                self.expression(&found.consequent, runs);
                self.expression(&found.alternate, runs);
            }
            Expression::LogicalExpression(found) => {
                self.expression(&found.left, runs);
                self.expression(&found.right, runs);
            }
            Expression::SequenceExpression(found) => {
                found.expressions.iter().for_each(|each| self.expression(each, runs));
            }
            Expression::AssignmentExpression(found) => self.expression(&found.right, false),
            Expression::ArrayExpression(found) => {
                for element in &found.elements {
                    match element {
                        ArrayExpressionElement::SpreadElement(spread) => self.expression(&spread.argument, runs),
                        other => self.value(other.as_expression(), runs),
                    }
                }
            }
            Expression::ObjectExpression(found) => {
                for property in &found.properties {
                    match property {
                        ObjectPropertyKind::ObjectProperty(property) => self.expression(&property.value, false),
                        ObjectPropertyKind::SpreadProperty(spread) => self.expression(&spread.argument, false),
                    }
                }
            }
            Expression::BinaryExpression(found) => {
                self.expression(&found.left, false);
                self.expression(&found.right, false);
            }
            Expression::UnaryExpression(found) if found.operator != UnaryOperator::Void => {
                self.expression(&found.argument, false);
            }
            Expression::TemplateLiteral(found) => {
                found.expressions.iter().for_each(|hole| self.expression(hole, false));
            }
            Expression::NewExpression(found) => self.arguments(&found.arguments),
            Expression::StaticMemberExpression(found) => self.expression(&found.object, false),
            Expression::ComputedMemberExpression(found) => {
                self.expression(&found.object, false);
                self.expression(&found.expression, false);
            }
            _ => {}
        }
    }

    pub(super) fn arguments(&mut self, list: &'a [Argument<'a>]) {
        for argument in list {
            match argument {
                Argument::SpreadElement(spread) => self.expression(&spread.argument, false),
                other => self.value(other.as_expression(), false),
            }
        }
    }
}
