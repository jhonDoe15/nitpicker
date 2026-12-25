//! Changes that mark something as done.
use crate::typescript::failures::calls::view::{argument, literal};
use crate::typescript::failures::calls::{Act, Called};
use crate::wording::things::things;
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

const FLAGS: &[&str] = &["sent", "done", "completed", "finished", "processed"];
const STATES: &[&str] = &[
    "sent",
    "done",
    "complete",
    "completed",
    "finished",
    "processed",
    "deleted",
    "removed",
    "revoked",
    "canceled",
    "cancelled",
    "archived",
    "success",
];

/// A fixed word for done, as a text or as the member of an enum.
fn says_done(value: &Expression) -> bool {
    let word = match value.get_inner_expression() {
        Expression::StaticMemberExpression(member) => Some(member.property.name.to_string()),
        value => literal(value),
    };
    word.is_some_and(|word| STATES.contains(&word.to_ascii_lowercase().as_str()))
}

fn sets_done(object: &ObjectExpression) -> bool {
    object.properties.iter().any(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return false;
        };
        let Some(key) = property
            .key
            .static_name()
            .and_then(|name| name.as_str().map(str::to_string))
        else {
            return false;
        };
        let value = property.value.get_inner_expression();
        match value {
            _ if key == "where" => false,
            Expression::ObjectExpression(inner) => sets_done(inner),
            _ if key == "status" || key == "state" => says_done(value),
            Expression::BooleanLiteral(flag) => flag.value && FLAGS.contains(&key.as_str()),
            Expression::NullLiteral(_) => false,
            _ => key.strip_suffix("At").is_some_and(|flag| FLAGS.contains(&flag)),
        }
    })
}

/// What a call gives to a change, wherever in the call it stands.
fn gives_done(call: &CallExpression) -> bool {
    let given = call.arguments.iter().filter_map(|argument| argument.as_expression());
    let is_said = given.map(Expression::get_inner_expression).any(|value| match value {
        Expression::ObjectExpression(object) => sets_done(object),
        _ => false,
    });
    let before = match call.callee.get_inner_expression() {
        Expression::StaticMemberExpression(member) => match member.object.get_inner_expression() {
            Expression::CallExpression(before) => gives_done(before),
            _ => false,
        },
        _ => false,
    };
    is_said || before
}

pub fn marks_done(called: &Called, call: &CallExpression) -> bool {
    match called.act {
        Some(Act::Finish) => {
            let says_what = !things(&called.name).is_empty();
            called.first_word() == "mark" || (argument(call, 0).is_some() && (says_what || called.has_thing()))
        }
        Some(Act::Patch | Act::Store) => gives_done(call),
        _ => false,
    }
}
