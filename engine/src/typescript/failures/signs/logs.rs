//! Log lines, and reports to an error service.
use crate::typescript::failures::calls::Called;
use crate::typescript::failures::calls::view::{View, view};
use crate::typescript::support::words::words;
use oxc_ast::ast::{CallExpression, Expression, Statement};

const LOGGERS: &[&str] = &["console", "logger", "log", "sentry", "debug", "winston", "pino", "bugsnag", "rollbar"];
const SERVICES: &[&str] = &["sentry", "bugsnag", "rollbar"];
const REPORTS: &[&str] = &["captureException", "captureError", "captureMessage", "reportError", "recordException"];

const THROWING: &[&str] = &["throw", "throws", "rethrow", "reject"];

/// Who hears of a failure that the code itself drops. A report is also a log.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Told {
    Log,
    Report,
}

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

fn told_by_call(call: &CallExpression) -> Told {
    let called = Called::named(&call.callee);
    let is_service = |name: &str| words(name).last().is_some_and(|word| SERVICES.contains(&word.as_str()));
    let is_report = called.shown.split('.').any(|name| REPORTS.contains(&name) || is_service(name));
    if is_report { Told::Report } else { Told::Log }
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
        Statement::ExpressionStatement(line) => told(&line.expression).is_some(),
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

/// The expression only logs, and to whom.
pub fn told(expression: &Expression) -> Option<Told> {
    match view(expression) {
        View::Call(call) => is_log(call).then(|| told_by_call(call)),
        View::Other(Expression::UnaryExpression(unary)) if unary.operator.is_void() => told(&unary.argument),
        _ => None,
    }
}

/// Who hears of the failure from these statements, also where only one side of a condition says it.
pub fn told_by(statements: &[Statement]) -> Option<Told> {
    let each = statements.iter().filter_map(|statement| match statement {
        Statement::ExpressionStatement(line) => told(&line.expression),
        Statement::BlockStatement(block) => told_by(&block.body),
        Statement::IfStatement(branch) => {
            let other = branch.alternate.as_ref().map(std::slice::from_ref).and_then(told_by);
            told_by(std::slice::from_ref(&branch.consequent)).max(other)
        }
        _ => None,
    });
    each.max()
}
