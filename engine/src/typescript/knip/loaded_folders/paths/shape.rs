//! The parts of a call that say which files it answers with.
use super::module::{Function, key_name};
use super::text::Text;
use oxc_ast::ast::{ArrowFunctionBody, CallExpression, Expression, ObjectExpression, ObjectPropertyKind, Statement};

pub fn property<'b>(object: &'b ObjectExpression<'b>, name: &str) -> Option<&'b Expression<'b>> {
    object.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) if key_name(&property.key).as_deref() == Some(name) => {
            Some(&property.value)
        }
        _ => None,
    })
}

pub fn is_true(expression: &Expression) -> bool {
    matches!(expression.get_inner_expression(), Expression::BooleanLiteral(literal) if literal.value)
}

pub fn option<'b>(call: &'b CallExpression<'b>, name: &str) -> Option<&'b Expression<'b>> {
    call.arguments.iter().skip(1).find_map(|argument| match argument.as_expression()?.get_inner_expression() {
        Expression::ObjectExpression(options) => property(options, name),
        _ => None,
    })
}

/// The names that `readdir` answers with.
pub fn listed(call: &CallExpression) -> Text {
    let is_deep = call.arguments.iter().skip(1).any(|argument| match argument.as_expression() {
        Some(Expression::ObjectExpression(options)) => property(options, "recursive").is_some_and(is_true),
        _ => false,
    });
    if is_deep { Text::unknown_path() } else { Text::unknown() }
}

/// The value a callback answers with.
pub fn returned<'b>(function: Function<'b>) -> Option<&'b Expression<'b>> {
    let body = match function {
        Function::Plain(function) => &function.body.as_ref()?.statements,
        Function::Arrow(arrow) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => &body.statements,
            answer => return answer.as_expression(),
        },
    };
    body.iter().find_map(|statement| match statement {
        Statement::ReturnStatement(answer) => answer.argument.as_ref(),
        _ => None,
    })
}
