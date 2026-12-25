use super::shapes::{Decl, Shape, Type, key_name};
use oxc_ast::ast::{Argument, Decorator, Expression, ObjectExpression, ObjectPropertyKind};

fn limit(decl: &mut Decl, name: &str, value: Option<f64>) {
    match name {
        "positive" | "IsPositive" => decl.refuses_zero = true,
        "nonnegative" => decl.allows_zero = true,
        "gt" if value.is_some_and(|value| value >= 0.0) => decl.refuses_zero = true,
        "min" | "Min" | "gte" => match value {
            Some(value) if value > 0.0 => {
                decl.refuses_zero = true;
                decl.refuses_empty = true;
            }
            Some(0.0) => decl.allows_zero = true,
            _ => {}
        },
        "minlength" | "minLength" | "MinLength" if value.is_some_and(|value| value > 0.0) => {
            decl.refuses_empty = true;
        }
        "IsNotEmpty" => decl.refuses_empty = true,
        _ => {}
    }
}

fn first<'b>(expression: &'b Expression<'b>) -> Option<&'b Expression<'b>> {
    match expression.without_parentheses() {
        Expression::ArrayExpression(array) => array.elements.first()?.as_expression(),
        other => Some(other),
    }
}

fn number(expression: Option<&Expression>) -> Option<f64> {
    match expression?.without_parentheses() {
        Expression::NumericLiteral(literal) => Some(literal.value),
        _ => None,
    }
}

fn explains_zero(expression: &Expression) -> bool {
    let Expression::StringLiteral(text) = expression else {
        return false;
    };
    let text = text.value.as_str().unwrap_or_default();
    ["0=", "0 =", "0:", "0 means"].iter().any(|sign| {
        text.match_indices(sign)
            .any(|(at, _)| !text[..at].ends_with(|before: char| before.is_ascii_digit()))
    })
}

pub fn is_zero(expression: &Expression) -> bool {
    number(Some(expression)) == Some(0.0)
}

pub fn schema_fields(object: &ObjectExpression) -> Shape {
    let found = object.properties.iter().filter_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => Some((key_name(&property.key)?, schema_field(&property.value))),
        ObjectPropertyKind::SpreadProperty(_) => None,
    });
    found.collect()
}

fn mongoose_type(name: &str) -> Type {
    match name {
        "Boolean" => Type::Flag,
        "Number" => Type::Number,
        "String" => Type::Text,
        _ => Type::Other,
    }
}

pub fn schema_field(value: &Expression) -> Decl {
    let mut decl = Decl::default();
    match value.without_parentheses() {
        Expression::ArrayExpression(_) => decl.kind = Some(Type::Other),
        Expression::Identifier(name) => decl.kind = Some(mongoose_type(&name.name)),
        Expression::ObjectExpression(object) => mongoose_field(&mut decl, object),
        other => zod_field(&mut decl, other),
    }
    decl
}

fn mongoose_field(decl: &mut Decl, object: &ObjectExpression) {
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        let value = property.value.without_parentheses();
        match key_name(&property.key).as_deref() {
            Some("type") => {
                if matches!(value, Expression::ArrayExpression(_)) {
                    decl.kind = Some(Type::Other);
                }
                if let Expression::Identifier(name) = value {
                    decl.kind = Some(mongoose_type(&name.name));
                }
            }
            Some("validate") => {
                if let Expression::ObjectExpression(validators) = value {
                    mongoose_field(decl, validators);
                }
            }
            Some("comment" | "description") => decl.shows_zero |= explains_zero(value),
            Some(name @ ("min" | "minlength" | "minLength")) => limit(decl, name, number(first(value))),
            Some("required") if matches!(first(value), Some(Expression::BooleanLiteral(found)) if found.value) => {
                decl.refuses_empty = true;
            }
            Some("default") => {
                decl.default = match value {
                    Expression::BooleanLiteral(found) => Some(found.value.to_string()),
                    Expression::NumericLiteral(found) => {
                        decl.shows_zero |= found.value == 0.0;
                        Some(found.value.to_string())
                    }
                    Expression::StringLiteral(found) => found.value.as_str().map(String::from),
                    _ => None,
                }
            }
            _ => {}
        }
    }
}

fn zod_field(decl: &mut Decl, expression: &Expression) {
    let Expression::CallExpression(call) = expression.without_parentheses() else {
        return;
    };
    let Expression::StaticMemberExpression(member) = call.callee.without_parentheses() else {
        return;
    };
    let name = member.property.name.as_str();
    match name {
        "boolean" => decl.kind = Some(Type::Flag),
        "number" | "int" => decl.kind = decl.kind.or(Some(Type::Number)),
        "string" => decl.kind = Some(Type::Text),
        "default" => {
            decl.shows_zero |= call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .is_some_and(is_zero);
        }
        "array" | "object" | "date" | "enum" | "union" | "record" => decl.kind = Some(Type::Other),
        _ => limit(
            decl,
            name,
            number(call.arguments.first().and_then(Argument::as_expression)),
        ),
    }
    zod_field(decl, &member.object);
}

pub fn decorated(decl: &mut Decl, decorators: &[Decorator]) {
    for decorator in decorators {
        let Expression::CallExpression(call) = &decorator.expression else {
            continue;
        };
        let Expression::Identifier(name) = &call.callee else {
            continue;
        };
        let first = call.arguments.first().and_then(Argument::as_expression);
        limit(decl, &name.name, number(first));
        if let Some(Expression::ObjectExpression(options)) = first {
            let mut stated = Decl::default();
            mongoose_field(&mut stated, options);
            decl.shows_zero |= stated.shows_zero;
        }
    }
}
