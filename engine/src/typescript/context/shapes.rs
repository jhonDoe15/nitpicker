use super::members::{Reader, statements_in, statements_within};
use crate::context::Shape;
use oxc_ast::ast::{Argument, ArrowFunctionBody, AssignmentTarget, BindingPattern, CallExpression};
use oxc_ast::ast::{Expression, FormalParameters, Function, Statement};
use oxc_syntax::operator::AssignmentOperator;

enum Body<'b, 'a> {
    None,
    Statements(&'b [Statement<'a>]),
    Value(&'b Expression<'a>),
}

pub struct Callable<'b, 'a> {
    names: Vec<Option<&'b str>>,
    rest: bool,
    body: Body<'b, 'a>,
}

fn names<'b>(parameters: &'b FormalParameters) -> (Vec<Option<&'b str>>, bool) {
    let name = |pattern: &'b BindingPattern| match pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        _ => None,
    };
    let mut found: Vec<Option<&str>> = parameters.items.iter().map(|item| name(&item.pattern)).collect();
    if let Some(rest) = &parameters.rest {
        found.push(name(&rest.rest.argument));
    }
    (found, parameters.rest.is_some())
}

impl<'b, 'a> Callable<'b, 'a> {
    pub fn function(function: &'b Function<'a>) -> Self {
        let (names, rest) = names(&function.params);
        let body = function
            .body
            .as_ref()
            .map_or(Body::None, |body| Body::Statements(&body.statements));
        Callable { names, rest, body }
    }

    pub fn expression(value: &'b Expression<'a>) -> Option<Self> {
        match value.without_parentheses() {
            Expression::FunctionExpression(function) => Some(Self::function(function)),
            Expression::ArrowFunctionExpression(arrow) => {
                let (names, rest) = names(&arrow.params);
                let body = match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => Body::Statements(&body.statements),
                    other => other.as_expression().map_or(Body::None, Body::Value),
                };
                Some(Callable { names, rest, body })
            }
            _ => None,
        }
    }

    pub fn parameters(&self) -> u32 {
        self.names.len() as u32
    }

    pub fn statements(&self) -> u32 {
        match &self.body {
            Body::None => 0,
            Body::Value(value) => 1 + statements_within(value),
            Body::Statements(statements) => statements
                .iter()
                .map(|statement| {
                    let silent = matches!(statement, Statement::EmptyStatement(_) | Statement::BlockStatement(_));
                    u32::from(!silent) + statements_in(statement)
                })
                .sum(),
        }
    }

    fn holds(&self, node: &Expression) -> bool {
        matches!(node.without_parentheses(), Expression::Identifier(id) if self.names.contains(&Some(id.name.as_str())))
    }
}

fn outer(reader: &Reader, callable: &Callable, name: &str) -> bool {
    reader.bound.contains(name) && !callable.names.contains(&Some(name))
}

fn field(reader: &Reader, callable: &Callable, node: &Expression) -> bool {
    match node.without_parentheses() {
        Expression::Identifier(id) => outer(reader, callable, &id.name),
        Expression::StaticMemberExpression(member) => matches!(member.object, Expression::ThisExpression(_)),
        Expression::PrivateFieldExpression(member) => matches!(member.object, Expression::ThisExpression(_)),
        _ => false,
    }
}

fn own_callee(reader: &Reader, callable: &Callable, callee: &Expression) -> bool {
    match callee.without_parentheses() {
        Expression::Identifier(id) => outer(reader, callable, &id.name),
        Expression::Super(_) => true,
        Expression::StaticMemberExpression(member) => {
            let object = &member.object;
            matches!(object, Expression::ThisExpression(_) | Expression::Super(_)) || field(reader, callable, object)
        }
        Expression::PrivateFieldExpression(member) => matches!(member.object, Expression::ThisExpression(_)),
        _ => false,
    }
}

fn hands_on(reader: &Reader, callable: &Callable, call: &CallExpression) -> bool {
    let count = callable.names.len();
    let same = |at: usize, argument: &Argument| {
        let passed = match argument {
            Argument::SpreadElement(spread) if callable.rest && at + 1 == count => Some(&spread.argument),
            Argument::SpreadElement(_) => None,
            _ if callable.rest && at + 1 == count => None,
            other => other.as_expression(),
        };
        matches!(passed, Some(Expression::Identifier(id)) if callable.names[at] == Some(id.name.as_str()))
    };
    call.arguments.len() == count
        && call
            .arguments
            .iter()
            .enumerate()
            .all(|(at, argument)| same(at, argument))
        && own_callee(reader, callable, &call.callee)
}

fn passes_on(reader: &Reader, callable: &Callable, value: &Expression) -> bool {
    match value.without_parentheses() {
        Expression::CallExpression(call) => hands_on(reader, callable, call),
        Expression::AwaitExpression(awaited) => passes_on(reader, callable, &awaited.argument),
        _ => false,
    }
}

fn assigned<'b, 'a>(reader: &Reader, callable: &Callable, statement: &'b Statement<'a>) -> Option<&'b Expression<'a>> {
    let Statement::ExpressionStatement(statement) = statement else {
        return None;
    };
    let Expression::AssignmentExpression(assignment) = &statement.expression else {
        return None;
    };
    let stored = match &assignment.left {
        AssignmentTarget::AssignmentTargetIdentifier(id) => outer(reader, callable, &id.name),
        AssignmentTarget::StaticMemberExpression(member) => matches!(member.object, Expression::ThisExpression(_)),
        AssignmentTarget::PrivateFieldExpression(member) => matches!(member.object, Expression::ThisExpression(_)),
        _ => false,
    };
    (stored && assignment.operator == AssignmentOperator::Assign).then_some(&assignment.right)
}

fn returns_this(statement: &Statement) -> bool {
    let Statement::ReturnStatement(back) = statement else {
        return false;
    };
    matches!(back.argument, Some(Expression::ThisExpression(_)))
}

fn returned(reader: &Reader, callable: &Callable, value: &Expression) -> Shape {
    match value.without_parentheses() {
        value if callable.names.is_empty() && field(reader, callable, value) => Shape::Accessor,
        Expression::NewExpression(_) | Expression::ObjectExpression(_) => Shape::Factory,
        value if passes_on(reader, callable, value) => Shape::PassThrough,
        _ => Shape::Body,
    }
}

pub fn method(reader: &Reader, callable: &Callable) -> Shape {
    let one = callable.names.len() == 1;
    let stores_parameter =
        |statement| one && assigned(reader, callable, statement).is_some_and(|value| callable.holds(value));
    match &callable.body {
        Body::None => Shape::Body,
        Body::Value(value) => returned(reader, callable, value),
        Body::Statements([Statement::ReturnStatement(back)]) => back
            .argument
            .as_ref()
            .map_or(Shape::Body, |value| returned(reader, callable, value)),
        Body::Statements([Statement::ExpressionStatement(only)]) if passes_on(reader, callable, &only.expression) => {
            Shape::PassThrough
        }
        Body::Statements([only]) if stores_parameter(only) => Shape::Accessor,
        Body::Statements([set, back]) if stores_parameter(set) && returns_this(back) => Shape::Accessor,
        Body::Statements(_) => Shape::Body,
    }
}

fn calls_super(statement: &Statement) -> bool {
    let Statement::ExpressionStatement(only) = statement else {
        return false;
    };
    let Expression::CallExpression(call) = &only.expression else {
        return false;
    };
    matches!(call.callee, Expression::Super(_))
}

fn stored_value(callable: &Callable, value: &Expression) -> bool {
    let value = value.without_parentheses();
    if callable.holds(value) || value.is_literal() {
        return true;
    }
    let Expression::NewExpression(made) = value else {
        return false;
    };
    made.arguments.iter().all(|argument| {
        argument
            .as_expression()
            .is_some_and(|argument| callable.holds(argument) || argument.is_literal())
    })
}

pub fn constructor(reader: &Reader, callable: &Callable) -> Shape {
    let Body::Statements(statements) = &callable.body else {
        return Shape::Accessor;
    };
    let wiring = statements.iter().all(|statement| {
        let stored = assigned(reader, callable, statement).is_some_and(|value| stored_value(callable, value));
        calls_super(statement) || stored
    });
    if wiring { Shape::Accessor } else { Shape::Body }
}
