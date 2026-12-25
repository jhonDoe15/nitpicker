//! Log lines, and reports to an error service.
use crate::typescript::failures::calls::Called;
use crate::typescript::failures::calls::view::{View, view};
use crate::typescript::support::words::words;
use oxc_ast::ast::{CallExpression, Expression, Statement};

const LOGGERS: &[&str] = &["console", "logger", "log", "sentry", "debug", "winston", "pino", "bugsnag", "rollbar"];
const REPORTS: &[&str] = &["captureException", "captureError", "captureMessage", "reportError", "recordException"];

const THROWING: &[&str] = &["throw", "throws", "rethrow", "reject"];

/// The name says that the call ends in an exception: `logAndRethrow`.
pub fn is_throwing(name: &str) -> bool {
    words(name).iter().any(|word| THROWING.contains(&word.as_str()))
}

pub fn is_log(call: &CallExpression) -> bool {
    let called = Called::named(&call.callee);
    if is_throwing(&called.name) {
        return false;
    }
    let mut names = called.shown.split('.');
    names.any(|name| {
        let words = words(name);
        let is_logger = words.last().is_some_and(|word| LOGGERS.contains(&word.as_str()));
        is_logger || words.first().is_some_and(|word| word == "log") || REPORTS.contains(&name)
    })
}

fn is_plain(value: &Expression) -> bool {
    !matches!(
        value.get_inner_expression(),
        Expression::AwaitExpression(_) | Expression::NewExpression(_) | Expression::AssignmentExpression(_)
    )
}

/// The statement only logs, or gets ready what is logged.
pub fn only_logs(statement: &Statement) -> bool {
    match statement {
        Statement::ExpressionStatement(line) => logs(&line.expression),
        Statement::VariableDeclaration(variables) => {
            variables.declarations.iter().all(|each| each.init.as_ref().is_none_or(is_plain))
        }
        Statement::IfStatement(branch) => {
            only_logs(&branch.consequent) && branch.alternate.as_ref().is_none_or(only_logs)
        }
        Statement::BlockStatement(block) => block.body.iter().all(only_logs),
        Statement::EmptyStatement(_) => true,
        _ => false,
    }
}

pub fn logs(expression: &Expression) -> bool {
    match view(expression) {
        View::Call(call) => is_log(call),
        View::Other(Expression::UnaryExpression(unary)) if unary.operator.is_void() => logs(&unary.argument),
        _ => false,
    }
}
