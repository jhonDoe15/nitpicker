//! The parts of a call that say which files it answers with.
use super::module::key_name;
use super::text::Text;
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

pub fn property<'b>(object: &'b ObjectExpression<'b>, name: &str) -> Option<&'b Expression<'b>> {
    object.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) if key_name(&property.key).as_deref() == Some(name) => {
            Some(&property.value)
        }
        _ => None,
    })
}

pub fn is_true(expression: &Expression) -> bool {
    matches!(expression.get_inner_expression(), Expression::BooleanLiteral(literal) if literal.value)
}

pub fn option<'b>(call: &'b CallExpression<'b>, name: &str) -> Option<&'b Expression<'b>> {
    call.arguments
        .iter()
        .skip(1)
        .find_map(|argument| match argument.as_expression()?.get_inner_expression() {
            Expression::ObjectExpression(options) => property(options, name),
            _ => None,
        })
}

/// Whether `readdir` also reads the folders below.
pub fn is_deep(call: &CallExpression) -> bool {
    option(call, "recursive").is_some_and(is_true)
}

/// The names that `readdir` answers with.
pub fn listed(call: &CallExpression) -> Text {
    if is_deep(call) {
        Text::unknown_path()
    } else {
        Text::unknown()
    }
}

/// `Object.freeze(value)`, which answers with the value.
pub fn is_frozen(call: &CallExpression) -> bool {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return false;
    };
    let is_object =
        matches!(member.object.get_inner_expression(), Expression::Identifier(owner) if owner.name == "Object");
    is_object && member.property.name == "freeze"
}
