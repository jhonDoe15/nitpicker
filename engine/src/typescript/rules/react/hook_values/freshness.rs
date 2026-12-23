//! Whether every return of a function builds its value, or the wanted part of it, anew on each call.
use oxc_ast::ast::{ArrowFunctionExpression, Expression, Function, FunctionBody};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Want {
    Whole,
    Key(String),
    Index(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Object,
    Array,
    Function,
}

impl Kind {
    pub fn noun(self) -> &'static str {
        match self {
            Kind::Object => "object",
            Kind::Array => "array",
            Kind::Function => "function",
        }
    }

    pub fn stabiliser(self) -> &'static str {
        match self {
            Kind::Function => "useCallback",
            Kind::Object | Kind::Array => "useMemo",
        }
    }
}

/// The body of a function that a call by name can reach.
#[derive(Clone, Copy)]
pub enum Body<'b, 'a> {
    Block(&'b FunctionBody<'a>),
    Expression(&'b Expression<'a>),
}

pub fn function_body<'b, 'a>(function: &'b Function<'a>) -> Option<Body<'b, 'a>> {
    let plain = !function.r#async && !function.generator;
    function.body.as_deref().filter(|_| plain).map(Body::Block)
}

pub fn arrow_body<'b, 'a>(arrow: &'b ArrowFunctionExpression<'a>) -> Option<Body<'b, 'a>> {
    if arrow.r#async {
        return None;
    }
    match arrow.get_expression() {
        Some(expression) => Some(Body::Expression(expression)),
        None => arrow.get_function_body().map(Body::Block),
    }
}

