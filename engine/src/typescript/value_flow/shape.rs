use super::value::{Origin, Place};
use oxc_ast::ast::{ArrowFunctionBody, ArrowFunctionExpression, Class, Expression, FunctionBody};
use oxc_span::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Copy)]
pub enum Function<'a> {
    Declared(&'a oxc_ast::ast::Function<'a>),
    Arrow(&'a ArrowFunctionExpression<'a>),
}

impl<'a> Function<'a> {
    pub fn written(expression: &'a Expression<'a>) -> Option<Function<'a>> {
        match expression.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => Some(Function::Arrow(arrow)),
            Expression::FunctionExpression(function) => Some(Function::Declared(function)),
            _ => None,
        }
    }

    pub fn span(self) -> Span {
        match self {
            Function::Declared(function) => function.span,
            Function::Arrow(arrow) => arrow.span,
        }
    }

    pub fn parameters(self) -> &'a oxc_ast::ast::FormalParameters<'a> {
        match self {
            Function::Declared(function) => &function.params,
            Function::Arrow(arrow) => &arrow.params,
        }
    }

    pub fn body(self) -> Option<&'a FunctionBody<'a>> {
        match self {
            Function::Declared(function) => function.body.as_deref(),
            Function::Arrow(arrow) => match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => Some(body),
                _ => None,
            },
        }
    }
}

#[derive(Clone)]
pub struct Field<'a> {
    pub value: Value<'a>,
    pub written: Option<Place>,
}

#[derive(Clone, Default)]
pub struct Object<'a> {
    pub fields: BTreeMap<String, Field<'a>>,
    pub rest: Option<Value<'a>>,
}

#[derive(Clone, Default)]
pub enum Shape<'a> {
    #[default]
    Plain,
    Caller,
    Request(Option<Place>),
    Literal(Rc<str>),
    Object(Rc<Object<'a>>),
    List(Rc<Value<'a>>),
    Function(usize, Function<'a>, Option<Rc<Value<'a>>>),
    Module(usize),
    Class(usize, &'a Class<'a>),
    Instance(usize, &'a Class<'a>),
    Foreign {
        source: Rc<str>,
        name: Rc<str>,
    },
    Price(Rc<Field<'a>>),
    Schema(Rc<Schema<'a>>),
}

impl Shape<'_> {
    pub fn is_plain(&self) -> bool {
        matches!(self, Shape::Plain | Shape::Caller)
    }
}

#[derive(Clone, Default)]
pub struct Schema<'a> {
    pub restricted: Vec<String>,
    pub keys: Vec<String>,
    pub literal: bool,
    pub closed: bool,
    pub checks: Vec<Check<'a>>,
}

#[derive(Clone)]
pub struct Check<'a> {
    pub path: String,
    pub rewrites: bool,
    pub callback: Value<'a>,
}

#[derive(Clone, Default)]
pub struct Value<'a> {
    pub origins: Vec<Origin>,
    pub stored: bool,
    pub secret: bool,
    pub priced: bool,
    pub bounds: u8,
    pub weight: u32,
    pub shape: Shape<'a>,
}
