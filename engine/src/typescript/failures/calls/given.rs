//! The values that a call is given, by their text, and what they are called in it.
use super::view::literal;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::{GetSpan, Span};

#[derive(Clone, Debug)]
pub struct Given {
    /// The member of an object, or `None` for an argument of its own.
    pub name: Option<String>,
    pub text: String,
}

fn members(object: &ObjectExpression, text: &impl Fn(Span) -> String, found: &mut Vec<Given>) {
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else { continue };
        let name = property.key.static_name().and_then(|name| name.as_str().map(str::to_string));
        collect(name, &property.value, text, found);
    }
}

fn collect(name: Option<String>, value: &Expression, text: &impl Fn(Span) -> String, found: &mut Vec<Given>) {
    match value.get_inner_expression() {
        Expression::ObjectExpression(object) => members(object, text, found),
        Expression::NewExpression(made) => {
            made.arguments.iter().filter_map(Argument::as_expression).for_each(|one| collect(None, one, text, found));
        }
        value => {
            let text = literal(value).filter(|_| value.is_string_literal()).unwrap_or_else(|| text(value.span()));
            found.push(Given { name, text });
        }
    }
}

/// `text` gives the source of a place in the call.
pub fn given(call: &CallExpression, text: impl Fn(Span) -> String) -> Vec<Given> {
    let mut found = Vec::new();
    call.arguments.iter().filter_map(Argument::as_expression).for_each(|one| collect(None, one, &text, &mut found));
    found
}

pub fn of_value(value: &Expression, text: impl Fn(Span) -> String) -> Vec<Given> {
    let mut found = Vec::new();
    collect(None, value, &text, &mut found);
    found
}

/// The thing is made under the id it was looked up by, so a second one is refused.
pub fn has_same_id(read: &[Given], reads_by_key: bool, made: &[Given]) -> bool {
    made.iter().any(|made| {
        let name = made.name.as_deref().unwrap_or_default().to_ascii_lowercase();
        let mut same = read.iter().filter(|read| read.text == made.text);
        match name.as_str() {
            "id" | "_id" => same.next().is_some(),
            "path" => same.any(|read| read.name.as_deref() == Some("path")),
            "name" => reads_by_key && same.any(|read| read.name.as_deref().is_none_or(|name| name == "Name")),
            _ => false,
        }
    })
}
