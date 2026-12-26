//! Values that say "nothing found", and the handlers that answer a failure with one of them.
use super::logs::{Told, only_logs, told, told_by};
use oxc_ast::ast::{
    ArrowFunctionBody, AssignmentTarget, Expression, FunctionBody, ObjectExpression, ObjectPropertyKind, Statement,
};
use oxc_span::GetSpan;

#[derive(Clone, PartialEq, Debug)]
pub enum Empty {
    Undefined,
    Null,
    False,
    List,
    /// An object, with what each of its members holds. `None` stands for zero.
    Object(Vec<(String, Option<Empty>)>),
}

/// Members that make an object a result that tells a failure from nothing.
const TELLING: &[&str] = &[
    "ok", "success", "loaded", "valid", "error", "errors", "failed", "isError", "hasError",
];

fn object(object: &ObjectExpression) -> Option<Empty> {
    let mut members = Vec::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        let name = property.key.static_name()?.as_str()?.to_string();
        if TELLING.contains(&name.as_str()) {
            return None;
        }
        let value = match property.value.get_inner_expression() {
            Expression::NumericLiteral(number) if number.value == 0.0 => None,
            value => Some(empty(value)?),
        };
        members.push((name, value));
    }
    Some(Empty::Object(members))
}

pub fn empty(value: &Expression) -> Option<Empty> {
    match value.get_inner_expression() {
        Expression::NullLiteral(_) => Some(Empty::Null),
        Expression::BooleanLiteral(literal) => (!literal.value).then_some(Empty::False),
        Expression::Identifier(name) => (name.name == "undefined").then_some(Empty::Undefined),
        Expression::ArrayExpression(list) => list.elements.is_empty().then_some(Empty::List),
        Expression::ObjectExpression(found) => object(found),
        _ => None,
    }
}

/// An empty value that stands in for a failure.
#[derive(Clone)]
pub struct Dropped {
    /// Where the empty value is written, or what stands for it.
    pub start: u32,
    pub empty: Empty,
    pub told: Option<Told>,
}

/// How a `catch` clause ends that does nothing but drop the failure.
pub enum Ending {
    /// It gives this value back.
    Returns(Dropped),
    /// It sets variables to an empty value.
    Sets(Dropped),
    /// It leaves everything as it was.
    Leaves { told: Option<Told> },
}

fn set_empty(statement: &Statement) -> Option<(u32, Empty)> {
    let Statement::ExpressionStatement(line) = statement else {
        return None;
    };
    let Expression::AssignmentExpression(set) = line.expression.get_inner_expression() else {
        return None;
    };
    let is_plain = set.operator.is_assign() && matches!(set.left, AssignmentTarget::AssignmentTargetIdentifier(_));
    let value = set.right.get_inner_expression();
    empty(value)
        .filter(|_| is_plain)
        .map(|empty| (value.span().start, empty))
}

pub fn ending(statements: &[Statement]) -> Option<Ending> {
    let told = told_by(statements);
    if let Some((Statement::ReturnStatement(last), before)) = statements.split_last() {
        let value = last.argument.as_ref().map(Expression::get_inner_expression);
        let empty = value.map_or(Some(Empty::Undefined), empty)?;
        let start = value.map_or(last.span.start, |value| value.span().start);
        return before
            .iter()
            .all(only_logs)
            .then_some(Ending::Returns(Dropped { start, empty, told }));
    }
    let set: Vec<(u32, Empty)> = statements.iter().filter_map(set_empty).collect();
    let all_log = statements
        .iter()
        .all(|statement| set_empty(statement).is_some() || only_logs(statement));
    match set.into_iter().next() {
        _ if !all_log => None,
        Some((start, empty)) => Some(Ending::Sets(Dropped { start, empty, told })),
        None => Some(Ending::Leaves { told }),
    }
}

fn of_block(body: &FunctionBody) -> Option<Dropped> {
    match ending(&body.statements)? {
        Ending::Returns(dropped) => Some(dropped),
        Ending::Leaves { told } => Some(Dropped {
            start: body.span.start,
            empty: Empty::Undefined,
            told,
        }),
        Ending::Sets(_) => None,
    }
}

/// What a handler of a failed promise gives back, when it is written in place and does nothing else.
pub fn handler(handler: &Expression) -> Option<Dropped> {
    match handler.get_inner_expression() {
        Expression::FunctionExpression(function) => of_block(function.body.as_ref()?),
        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => of_block(body),
            body => {
                let value = body.as_expression()?.get_inner_expression();
                let start = value.span().start;
                match empty(value) {
                    Some(empty) => Some(Dropped {
                        start,
                        empty,
                        told: None,
                    }),
                    None => told(value).map(|told| Dropped {
                        start,
                        empty: Empty::Undefined,
                        told: Some(told),
                    }),
                }
            }
        },
        _ => None,
    }
}
