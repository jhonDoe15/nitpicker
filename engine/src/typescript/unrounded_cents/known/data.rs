use super::schema::key_name;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxc_syntax::operator::UnaryOperator;

#[derive(Clone)]
pub enum Data {
    Number(f64),
    Object(Vec<(String, Data)>),
    List(Vec<Data>),
    Other,
}

pub fn data(expression: &Expression) -> Data {
    match expression.get_inner_expression() {
        Expression::NumericLiteral(number) => Data::Number(number.value),
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::UnaryNegation => {
            match data(&unary.argument) {
                Data::Number(number) => Data::Number(-number),
                _ => Data::Other,
            }
        }
        Expression::ArrayExpression(array) => Data::List(
            array
                .elements
                .iter()
                .map(|element| element.as_expression().map_or(Data::Other, data))
                .collect(),
        ),
        Expression::ObjectExpression(object) => Data::Object(
            object
                .properties
                .iter()
                .map(|property| match property {
                    ObjectPropertyKind::ObjectProperty(property) => {
                        (key_name(&property.key).unwrap_or_default(), data(&property.value))
                    }
                    ObjectPropertyKind::SpreadProperty(_) => (String::new(), Data::Other),
                })
                .collect(),
        ),
        Expression::CallExpression(call) => {
            let frozen = matches!(&call.callee, Expression::StaticMemberExpression(member)
                if member.property.name == "freeze");
            match call.arguments.first().and_then(|argument| argument.as_expression()) {
                Some(first) if frozen => data(first),
                _ => Data::Other,
            }
        }
        _ => Data::Other,
    }
}
