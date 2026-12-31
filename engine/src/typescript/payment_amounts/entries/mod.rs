mod finder;
mod routes;
mod serverless;

pub use finder::{collect, registered};

use crate::typescript::value_flow::{Function, Module, Top};
use oxc_ast::ast::{Argument, CallExpression, Class, Expression, MemberExpression};
use oxc_span::Span;
use serverless::{cast_type, is_serverless_handler_type};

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

pub fn function_of<'a>(expression: &'a Expression<'a>) -> Option<Function<'a>> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => Some(Function::Arrow(arrow)),
        Expression::FunctionExpression(function) => Some(Function::Declared(function)),
        _ => None,
    }
}

const MIDDLEWARE_METHODS: [&str; 4] = ["use", "before", "after", "onError"];
const HOOK_METHODS: [&str; 6] = ["use", "before", "after", "onError", "catch", "finally"];

fn push_gate<'a>(expression: &'a Expression<'a>, gates: &mut Vec<&'a Expression<'a>>) {
    let Expression::ArrayExpression(array) = expression.get_inner_expression() else {
        gates.push(expression);
        return;
    };
    for element in &array.elements {
        if let Some(item) = element.as_expression() {
            gates.push(item);
        }
    }
}

fn push_arguments<'a>(call: &'a CallExpression<'a>, gates: &mut Vec<&'a Expression<'a>>) {
    for argument in call.arguments.iter().filter_map(Argument::as_expression) {
        push_gate(argument, gates);
    }
}

fn is_middleware_call(call: &CallExpression) -> bool {
    call.callee
        .as_member_expression()
        .and_then(|member| member.static_property_name().and_then(oxc_str::JSStr::as_str))
        .is_some_and(|name| MIDDLEWARE_METHODS.contains(&name))
}

fn chained_gates<'a>(expression: &'a Expression<'a>, gates: &mut Vec<&'a Expression<'a>>) {
    let mut current = expression.get_inner_expression();
    while let Some(member) = current.as_member_expression() {
        current = member.object().get_inner_expression();
        let Expression::CallExpression(call) = current else {
            continue;
        };
        if is_middleware_call(call) {
            push_arguments(call, gates);
        }
        current = call.callee.get_inner_expression();
    }
}

struct Unwrap<'m, 'g, 'a> {
    source: Option<&'m Module<'a>>,
    gates: &'g mut Vec<&'a Expression<'a>>,
    depth: usize,
    typed_handler: bool,
}

impl<'a> Unwrap<'_, '_, 'a> {
    fn expression(&mut self, expression: &'a Expression<'a>) -> Option<Function<'a>> {
        if self.depth > 4 {
            return None;
        }
        if let Some(source) = self.source
            && let Some(ts_type) = cast_type(expression)
        {
            self.typed_handler |= is_serverless_handler_type(source, ts_type);
        }
        let inner = expression.get_inner_expression();
        if let Some(found) = function_of(inner) {
            return Some(found);
        }
        if let (Some(source), Expression::Identifier(id)) = (self.source, inner) {
            self.depth += 1;
            let found = self.top(source, &id.name);
            self.depth -= 1;
            return found;
        }
        let Expression::CallExpression(call) = inner else {
            return None;
        };
        match call.callee.as_member_expression() {
            Some(member) => self.member_call(call, member),
            None => self.call_arguments(call),
        }
    }

    fn member_call(&mut self, call: &'a CallExpression<'a>, member: &'a MemberExpression<'a>) -> Option<Function<'a>> {
        let method = member.static_property_name().and_then(oxc_str::JSStr::as_str);
        if method != Some("handler")
            && let Some(chained) = self.expression(member.object())
        {
            push_arguments(call, self.gates);
            return Some(chained);
        }
        if method.is_some_and(|name| HOOK_METHODS.contains(&name)) {
            return None;
        }
        self.call_arguments(call)
    }

    fn call_arguments(&mut self, call: &'a CallExpression<'a>) -> Option<Function<'a>> {
        let found = call
            .arguments
            .iter()
            .filter_map(Argument::as_expression)
            .find_map(|inner| self.expression(inner))?;
        let named = call.arguments.iter().filter_map(Argument::as_expression);
        self.gates
            .extend(named.filter(|argument| matches!(argument, Expression::StringLiteral(_))));
        chained_gates(&call.callee, self.gates);
        self.gates.push(&call.callee);
        Some(found)
    }

    fn top(&mut self, source: &Module<'a>, local: &str) -> Option<Function<'a>> {
        match source.tops.get(local) {
            Some(Top::Function(function)) => Some(Function::Declared(function)),
            Some(Top::Variable(declarator)) => {
                if let Some(annotation) = declarator.type_annotation.as_deref() {
                    self.typed_handler |= is_serverless_handler_type(source, &annotation.type_annotation);
                }
                declarator.init.as_ref().and_then(|init| self.expression(init))
            }
            Some(Top::Expression(expression)) => self.expression(expression),
            _ => None,
        }
    }
}

pub fn wrapped<'a>(expression: &'a Expression<'a>, gates: &mut Vec<&'a Expression<'a>>) -> Option<Function<'a>> {
    let mut unwrap = Unwrap {
        source: None,
        gates,
        depth: 0,
        typed_handler: false,
    };
    unwrap.expression(expression)
}

pub fn top_function<'a>(
    source: &Module<'a>,
    local: &str,
    gates: &mut Vec<&'a Expression<'a>>,
) -> Option<(Function<'a>, bool)> {
    let mut unwrap = Unwrap {
        source: Some(source),
        gates,
        depth: 0,
        typed_handler: false,
    };
    let function = unwrap.top(source, local)?;
    Some((function, unwrap.typed_handler))
}

pub fn decorator_name<'a>(expression: &'a Expression<'a>) -> Option<&'a str> {
    match expression {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::CallExpression(call) => decorator_name(&call.callee),
        _ => None,
    }
}
