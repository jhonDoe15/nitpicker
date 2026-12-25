//! Small questions about expressions that several parts of the check ask.
use super::{Place, Sources};
use oxc_ast::ast::{Argument, CallExpression, Expression};

/// What is called on what: `kept.indexOf(..)` is (`indexOf`, `kept`).
pub fn method<'b>(call: &'b CallExpression<'b>) -> Option<(&'b str, &'b Expression<'b>)> {
    match call.callee.get_inner_expression() {
        Expression::StaticMemberExpression(member) => Some((member.property.name.as_str(), &member.object)),
        _ => None,
    }
}

pub fn argument<'b>(call: &'b CallExpression<'b>, at: usize) -> Option<&'b Expression<'b>> {
    call.arguments
        .get(at)
        .and_then(Argument::as_expression)
        .map(Expression::get_inner_expression)
}

/// A separator as text, with a byte and a line pattern written as the character they stand for.
pub fn separator(expression: &Expression) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str().map(str::to_string),
        Expression::NumericLiteral(literal) => char::from_u32(literal.value as u32).map(|found| found.to_string()),
        Expression::RegExpLiteral(literal) => match literal.regex.pattern.text.as_str() {
            "\\n" | "\\r?\\n" => Some("\n".to_string()),
            "\\r\\n" => Some("\r\n".to_string()),
            _ => None,
        },
        _ => None,
    }
}

impl<'b> Sources<'b> {
    /// The expression without the calls that give the same text again: `trim()` and `toString()`.
    pub fn unchanged(&self, expression: &'b Expression<'b>) -> &'b Expression<'b> {
        match expression.get_inner_expression() {
            Expression::CallExpression(call) => match method(call) {
                Some(("trim" | "trimEnd" | "trimStart", object)) => self.unchanged(object),
                Some(("toString", object)) if call.arguments.len() < 2 => self.unchanged(object),
                _ => expression.get_inner_expression(),
            },
            Expression::LogicalExpression(either) if either.operator.is_coalesce() => self.unchanged(&either.left),
            other => other,
        }
    }

    /// The whole of a place, as it is or as text.
    pub fn is_whole(&self, expression: &'b Expression<'b>, place: &Place) -> bool {
        self.place(self.unchanged(expression)).as_ref() == Some(place)
    }

    pub fn is_json_parse(&self, call: &CallExpression) -> bool {
        matches!(method(call), Some(("parse", Expression::Identifier(owner)))
            if owner.name == "JSON" && self.nodes.symbol(owner).is_none())
    }
}
