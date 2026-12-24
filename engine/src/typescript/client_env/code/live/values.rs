//! What the value of a name depends on.
use super::super::reads::key_text;
use super::{Live, Want};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;

impl<'m, 'b> Live<'m, 'b> {
    fn object(&mut self, object: &'b ObjectExpression<'b>, want: &Want) {
        let Some(wanted) = want.members.first() else { return self.regions.push((object.span, true)) };
        let rest = Want { members: want.members[1..].to_vec(), ..want.clone() };
        let mut spreads = Vec::new();
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) if key_text(&property.key).as_ref() == Some(wanted) => {
                    return self.value(&property.value, &rest);
                }
                ObjectPropertyKind::SpreadProperty(spread) => spreads.push(&spread.argument),
                _ => {}
            }
        }
        for spread in spreads {
            self.value(spread, want);
        }
    }

    /// What an expression that a name is set to depends on.
    pub(super) fn value(&mut self, expression: &'b Expression<'b>, want: &Want) {
        match expression.get_inner_expression() {
            Expression::ObjectExpression(object) => self.object(object, want),
            Expression::FunctionExpression(function) => self.function(function.span, &function.params, want),
            Expression::ArrowFunctionExpression(arrow) => self.function(arrow.span, &arrow.params, want),
            Expression::Identifier(identifier) => {
                if let Some(symbol) = self.module.symbol(identifier) {
                    self.symbol(symbol, want);
                }
            }
            Expression::CallExpression(call) if is_freeze(call) => {
                if let Some(frozen) = call.arguments.first().and_then(Argument::as_expression) {
                    self.value(frozen, want);
                }
            }
            other => self.regions.push((other.span(), true)),
        }
    }
}

fn is_freeze(call: &CallExpression) -> bool {
    matches!(&call.callee, Expression::StaticMemberExpression(member) if member.property.name == "freeze")
}
