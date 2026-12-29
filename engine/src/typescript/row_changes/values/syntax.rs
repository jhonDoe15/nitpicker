//! Reading what a piece of the tree spells out.
use oxc_ast::ast::{Argument, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey};

pub fn bare<'a, 'e>(mut expression: &'e Expression<'a>) -> &'e Expression<'a> {
    loop {
        expression = match expression {
            Expression::ParenthesizedExpression(inner) => &inner.expression,
            Expression::TSAsExpression(inner) => &inner.expression,
            Expression::TSSatisfiesExpression(inner) => &inner.expression,
            Expression::TSNonNullExpression(inner) => &inner.expression,
            Expression::TSTypeAssertion(inner) => &inner.expression,
            Expression::TSInstantiationExpression(inner) => &inner.expression,
            _ => return expression,
        };
    }
}

pub fn string<'a>(expression: &Expression<'a>) -> Option<&'a str> {
    match bare_of(expression) {
        Expression::StringLiteral(text) => text.value.as_str(),
        _ => None,
    }
}

fn bare_of<'a, 'e>(expression: &'e Expression<'a>) -> &'e Expression<'a> {
    bare(expression)
}

pub fn key<'a>(key: &PropertyKey<'a>) -> Option<&'a str> {
    match key {
        PropertyKey::StaticIdentifier(name) => Some(name.name.as_str()),
        PropertyKey::StringLiteral(text) => text.value.as_str(),
        _ => None,
    }
}

pub fn argument<'a, 'e>(arguments: &'e [Argument<'a>], index: usize) -> Option<&'e Expression<'a>> {
    arguments.get(index).and_then(Argument::as_expression)
}

pub fn object<'a, 'e>(expression: &'e Expression<'a>) -> Option<&'e ObjectExpression<'a>> {
    match bare(expression) {
        Expression::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

/// The named properties of an object literal, and whether it may have others.
pub fn entries<'a, 'e>(object: &'e ObjectExpression<'a>) -> (Vec<(&'a str, &'e Expression<'a>)>, bool) {
    let mut found = Vec::new();
    let mut open = false;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => match key(&property.key) {
                Some(name) if !property.computed => found.push((name, &property.value)),
                _ => open = true,
            },
            ObjectPropertyKind::SpreadProperty(_) => open = true,
        }
    }
    (found, open)
}

pub fn property<'a, 'e>(object: &'e ObjectExpression<'a>, name: &str) -> Option<&'e Expression<'a>> {
    entries(object)
        .0
        .into_iter()
        .find(|(found, _)| *found == name)
        .map(|(_, value)| value)
}

pub fn is_true(expression: &Expression) -> bool {
    matches!(bare(expression), Expression::BooleanLiteral(literal) if literal.value)
}

pub fn is_false(expression: &Expression) -> bool {
    matches!(bare(expression), Expression::BooleanLiteral(literal) if !literal.value)
}

pub fn is_empty(expression: &Expression) -> bool {
    match bare(expression) {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(name) => name.name == "undefined",
        Expression::UnaryExpression(unary) => unary.operator.is_void(),
        _ => false,
    }
}

/// The strings of an array literal, if it holds nothing else.
pub fn strings<'a>(expression: &Expression<'a>) -> Option<Vec<&'a str>> {
    let Expression::ArrayExpression(array) = bare(expression) else {
        return None;
    };
    array
        .elements
        .iter()
        .map(|element| element.as_expression().and_then(string))
        .collect()
}
