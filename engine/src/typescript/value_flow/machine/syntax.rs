//! What the rules read off the syntax of a way into the code.
use oxc_ast::ast::{Argument, Expression, FormalParameter};

use crate::typescript::value_flow::Function;

pub fn function_of<'a>(expression: &'a Expression<'a>) -> Option<Function<'a>> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => Some(Function::Arrow(arrow)),
        Expression::FunctionExpression(function) => Some(Function::Declared(function)),
        _ => None,
    }
}

pub fn decorator_name<'a>(expression: &'a Expression<'a>) -> Option<&'a str> {
    match expression {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::CallExpression(call) => decorator_name(&call.callee),
        _ => None,
    }
}

/// The path of the `.route('/x')` that a chain of calls starts from.
pub fn route_path(object: &Expression) -> Option<String> {
    let Expression::CallExpression(call) = object else {
        return None;
    };
    let member = call.callee.as_member_expression()?;
    match (
        member.static_property_name().and_then(oxc_str::JSStr::as_str),
        call.arguments.first(),
    ) {
        (Some("route"), Some(Argument::StringLiteral(path))) => path.value.as_str().map(String::from),
        _ => route_path(member.object()),
    }
}

pub fn parameter_name(parameter: &FormalParameter, at: usize) -> String {
    let id = parameter.pattern.get_binding_identifier();
    id.map_or_else(|| format!("argument{at}"), |id| id.name.to_string())
}
