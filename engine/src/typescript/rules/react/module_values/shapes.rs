//! `module-values/module-facts.mts`: what a value expression looks like, as far as the store and memo rules ask.
use oxc_ast::ast::{Argument, CallExpression, ChainElement, Expression, StaticMemberExpression};

/// A callee: a name, `owner.name`, or a call of one of those.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Callee {
    Name(String),
    Member { owner: String, name: String },
    Call { callee: Box<Callee>, argument_count: usize },
}

/// `ValueShape`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Name(String),
    Call { callee: Callee, argument_count: usize },
    Other,
}

enum Plain<'b, 'a> {
    Identifier(&'b str),
    Call(&'b CallExpression<'a>),
    Member(&'b StaticMemberExpression<'a>),
    Other,
}

fn from_element<'b, 'a>(element: &'b ChainElement<'a>) -> Plain<'b, 'a> {
    match element {
        ChainElement::CallExpression(call) => Plain::Call(call),
        ChainElement::TSNonNullExpression(wrapped) => unwrapped(&wrapped.expression),
        ChainElement::StaticMemberExpression(member) => Plain::Member(member),
        _ => Plain::Other,
    }
}

/// `unwrappedValue`: under parentheses, `as`, `satisfies` and `!`, with the optional-chain wrapper of oxc read as the
/// plain call or property access the compiler has.
fn unwrapped<'b, 'a>(expression: &'b Expression<'a>) -> Plain<'b, 'a> {
    match expression {
        Expression::ParenthesizedExpression(wrapped) => unwrapped(&wrapped.expression),
        Expression::TSAsExpression(wrapped) => unwrapped(&wrapped.expression),
        Expression::TSSatisfiesExpression(wrapped) => unwrapped(&wrapped.expression),
        Expression::TSNonNullExpression(wrapped) => unwrapped(&wrapped.expression),
        Expression::ChainExpression(chain) => from_element(&chain.expression),
        Expression::Identifier(identifier) => Plain::Identifier(identifier.name.as_str()),
        Expression::CallExpression(call) => Plain::Call(call),
        Expression::StaticMemberExpression(member) => Plain::Member(member),
        _ => Plain::Other,
    }
}

fn simple_callee(plain: &Plain) -> Option<Callee> {
    match plain {
        Plain::Identifier(name) => Some(Callee::Name((*name).to_string())),
        Plain::Member(member) => match &member.object {
            Expression::Identifier(owner) => Some(Callee::Member {
                owner: owner.name.to_string(),
                name: member.property.name.to_string(),
            }),
            _ => None,
        },
        _ => None,
    }
}

fn callee_shape(expression: &Expression) -> Option<Callee> {
    let callee = unwrapped(expression);
    if let Plain::Call(call) = &callee {
        let inner = simple_callee(&unwrapped(&call.callee))?;
        return Some(Callee::Call {
            callee: Box::new(inner),
            argument_count: call.arguments.len(),
        });
    }
    simple_callee(&callee)
}

/// `shapeOf`.
pub fn shape_of(expression: &Expression) -> Shape {
    match unwrapped(expression) {
        Plain::Identifier(name) => Shape::Name(name.to_string()),
        Plain::Call(call)
            if !call
                .arguments
                .iter()
                .any(|argument| matches!(argument, Argument::SpreadElement(_))) =>
        {
            match callee_shape(&call.callee) {
                Some(callee) => Shape::Call {
                    callee,
                    argument_count: call.arguments.len(),
                },
                None => Shape::Other,
            }
        }
        _ => Shape::Other,
    }
}
