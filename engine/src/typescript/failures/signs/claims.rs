//! Answers that claim success.
use super::empty::empty;
use crate::typescript::failures::calls::view::{View, argument, method, options, property, view};
use crate::typescript::support::words::words;
use oxc_ast::ast::{CallExpression, Expression, NewExpression, ObjectExpression, ObjectPropertyKind};
use oxc_span::{GetSpan, Span};

const CLAIMING: &[&str] = &["ok", "success", "done", "deleted", "revoked", "removed"];
/// Members that say what did not work.
const TROUBLE: &[&str] = &[
    "warning",
    "warnings",
    "warn",
    "partial",
    "incomplete",
    "degraded",
    "problem",
    "problems",
    "issue",
    "issues",
    "failed",
    "failure",
    "failures",
    "notice",
    "skipped",
];
const ANSWERING: &[&str] = &["json", "send", "jsonp", "end", "body", "text"];

/// What the code around an answer knows about its values.
pub trait Known<'b> {
    fn is_true(&mut self, value: &'b Expression<'b>) -> bool;
    /// The value tells how many items there were.
    fn tells_number(&mut self, region: Span) -> bool;
}

#[derive(Clone, Copy, PartialEq)]
enum Said {
    Success,
    /// It tells that something went wrong, or how many items there were.
    More,
    Nothing,
}

fn says_trouble(name: &str) -> bool {
    words(name).iter().any(|word| TROUBLE.contains(&word.as_str()))
}

fn object<'b>(object: &'b ObjectExpression<'b>, known: &mut impl Known<'b>) -> Said {
    let mut said = Said::Nothing;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        let name = property
            .key
            .static_name()
            .and_then(|name| name.as_str().map(str::to_string))
            .unwrap_or_default();
        let value = property.value.get_inner_expression();
        if CLAIMING.contains(&name.as_str()) && known.is_true(value) {
            said = Said::Success;
        } else if name.starts_with("error")
            || (says_trouble(&name) && !matches!(value, Expression::Identifier(_)) && empty(value).is_none())
            || matches!(value, Expression::NumericLiteral(_))
            || known.tells_number(value.span())
        {
            return Said::More;
        }
    }
    said
}

fn is_good(status: &Expression) -> Option<bool> {
    match status.get_inner_expression() {
        Expression::NumericLiteral(number) => Some((200.0..300.0).contains(&number.value)),
        _ => None,
    }
}

fn status_of(call: &CallExpression) -> Option<bool> {
    let (object, name) = method(call)?;
    match name {
        "status" | "code" | "sendStatus" | "writeHead" => argument(call, 0).and_then(is_good),
        _ => match view(object) {
            View::Call(before) => status_of(before),
            _ => None,
        },
    }
}

/// An answer that is sent: `res.json({ ok: true })`, `res.sendStatus(204)`.
pub fn answers<'b>(call: &'b CallExpression<'b>, known: &mut impl Known<'b>) -> bool {
    let Some((_, name)) = method(call) else { return false };
    let status = status_of(call).or_else(|| options(call).find_map(|given| is_good(property(given, "status")?)));
    if name == "sendStatus" {
        return status == Some(true);
    }
    if !ANSWERING.contains(&name) || status == Some(false) {
        return false;
    }
    match argument(call, 0).map(Expression::get_inner_expression) {
        Some(Expression::ObjectExpression(body)) => match object(body, known) {
            Said::Success => true,
            Said::More => false,
            Said::Nothing => status == Some(true),
        },
        Some(body) => status == Some(true) && !known.tells_number(body.span()),
        None => status == Some(true),
    }
}

fn response<'b>(made: &'b NewExpression<'b>, known: &mut impl Known<'b>) -> bool {
    let is_response = made
        .callee
        .get_identifier_reference()
        .is_some_and(|name| name.name.ends_with("Response"));
    let mut given = made.arguments.iter().filter_map(|argument| argument.as_expression());
    let body = given.next();
    let Some(Expression::ObjectExpression(settings)) = given.next().map(Expression::get_inner_expression) else {
        return false;
    };
    let is_good = property(settings, "status").and_then(is_good) == Some(true);
    is_response && is_good && !body.is_some_and(|body| known.tells_number(body.span()))
}

/// The value a function returns.
pub fn claims<'b>(value: &'b Expression<'b>, known: &mut impl Known<'b>) -> bool {
    match view(value) {
        View::Call(call) => answers(call, known) || known.is_true(value),
        View::Other(Expression::ObjectExpression(found)) => object(found, known) == Said::Success,
        View::Other(Expression::NewExpression(made)) => response(made, known),
        View::Other(other) => known.is_true(other),
        _ => false,
    }
}
