mod finder;
mod routes;

pub use finder::{collect, registered};

use crate::typescript::value_flow::Function;
use oxc_ast::ast::{Argument, Class, Expression};
use oxc_span::Span;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Request,
    Caller,
    Nest,
    Procedure,
    Event,
}

pub struct Handler<'a> {
    pub module: usize,
    pub function: Function<'a>,
    pub kind: Kind,
    pub names: Vec<String>,
    pub gates: Vec<&'a Expression<'a>>,
    pub decorators: Vec<&'a Expression<'a>>,
    pub schemas: Vec<&'a Expression<'a>>,
    pub class: Option<&'a Class<'a>>,
}

pub struct Route<'a> {
    pub module: usize,
    pub router: String,
    pub path: Option<String>,
    pub gates: Vec<&'a Expression<'a>>,
    pub target: Option<&'a Expression<'a>>,
    pub inline: Option<Span>,
    pub mounted: Vec<usize>,
}

#[derive(Default)]
pub struct Entries<'a> {
    pub handlers: Vec<Handler<'a>>,
    pub routes: Vec<Route<'a>>,
    pub mounts: Vec<Route<'a>>,
}

fn function_of<'a>(expression: &'a Expression<'a>) -> Option<Function<'a>> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => Some(Function::Arrow(arrow)),
        Expression::FunctionExpression(function) => Some(Function::Declared(function)),
        _ => None,
    }
}

pub fn wrapped<'a>(expression: &'a Expression<'a>, gates: &mut Vec<&'a Expression<'a>>) -> Option<Function<'a>> {
    if let Some(found) = function_of(expression) {
        return Some(found);
    }
    let Expression::CallExpression(call) = expression.get_inner_expression() else {
        return None;
    };
    let found = call
        .arguments
        .iter()
        .filter_map(Argument::as_expression)
        .find_map(|inner| wrapped(inner, gates));
    if found.is_some() {
        let named = call.arguments.iter().filter_map(Argument::as_expression);
        gates.extend(named.filter(|argument| matches!(argument, Expression::StringLiteral(_))));
        gates.push(&call.callee);
    }
    found
}

pub fn decorator_name<'a>(expression: &'a Expression<'a>) -> Option<&'a str> {
    match expression {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::CallExpression(call) => decorator_name(&call.callee),
        _ => None,
    }
}
