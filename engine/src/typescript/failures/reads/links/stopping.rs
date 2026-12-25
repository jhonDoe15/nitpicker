//! Functions that never return to their caller: they throw, or end the program.
use crate::typescript::failures::calls::view::{View, method, view};
use oxc_ast::ast::{ArrowFunctionBody, CallExpression, Expression, Function, Statement, TSType, TSTypeAnnotation};

/// Functions of Next.js and others that throw to leave the page.
const LEAVING: &[&str] = &["redirect", "permanentRedirect", "notFound", "forbidden", "unauthorized"];
const ENDING: &[&str] = &["exit", "abort"];
const PROGRAMS: &[&str] = &["process", "Deno", "Bun"];

/// A call that everybody knows to stop the code: `process.exit(1)`, `notFound()`.
pub fn is_end(call: &CallExpression) -> bool {
    match (view(&call.callee), method(call)) {
        (View::Name(name), _) => LEAVING.contains(&name.name.as_str()),
        (_, Some((object, name))) => {
            ENDING.contains(&name) && matches!(view(object), View::Name(root) if PROGRAMS.contains(&root.name.as_str()))
        }
        _ => false,
    }
}

fn is_never(annotation: Option<&TSTypeAnnotation>) -> bool {
    match annotation.map(|annotation| &annotation.type_annotation) {
        Some(TSType::TSNeverKeyword(_)) => true,
        Some(TSType::TSTypeReference(promise)) => promise.type_arguments.as_ref().is_some_and(|given| {
            matches!(given.params.first(), Some(TSType::TSNeverKeyword(_))) && given.params.len() == 1
        }),
        _ => false,
    }
}

/// The last statement throws, and none before it can leave.
fn only_throws(statements: &[Statement]) -> bool {
    let Some((last, before)) = statements.split_last() else { return false };
    let ends = match last {
        Statement::ThrowStatement(_) => true,
        Statement::ExpressionStatement(line) => {
            matches!(view(&line.expression), View::Call(call) if is_end(call))
        }
        _ => false,
    };
    let is_plain =
        |one: &Statement| matches!(one, Statement::ExpressionStatement(_) | Statement::VariableDeclaration(_));
    ends && before.iter().all(is_plain)
}

pub fn never_returns(function: &Function) -> bool {
    is_never(function.return_type.as_deref())
        || function.body.as_ref().is_some_and(|body| only_throws(&body.statements))
}

pub fn stops(value: &Expression) -> bool {
    match value.get_inner_expression() {
        Expression::FunctionExpression(function) => never_returns(function),
        Expression::ArrowFunctionExpression(arrow) => {
            is_never(arrow.return_type.as_deref())
                || matches!(&arrow.body, ArrowFunctionBody::FunctionBody(body) if only_throws(&body.statements))
        }
        _ => false,
    }
}
