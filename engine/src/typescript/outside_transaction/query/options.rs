use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference, ObjectPropertyKind};

#[derive(PartialEq)]
pub enum Carried {
    Yes,
    No,
    Unreadable,
}

pub fn position(method: &str, row: bool) -> usize {
    match method {
        "save" | "destroy" | "reload" | "restore" | "truncate" if row => 0,
        "update" | "increment" | "decrement" if row => 1,
        "findAll" | "findOne" | "count" | "destroy" | "findOrCreate" | "findAndCountAll" | "findCreateFind"
        | "truncate" | "restore" => 0,
        _ => 1,
    }
}

pub fn carried(
    call: &CallExpression,
    index: usize,
    resolve: &mut impl FnMut(&IdentifierReference) -> Option<Carried>,
) -> Carried {
    let spread = call
        .arguments
        .iter()
        .take(index + 1)
        .any(|given| matches!(given, Argument::SpreadElement(_)));
    if spread {
        return Carried::Unreadable;
    }
    match call.arguments.get(index).and_then(Argument::as_expression) {
        Some(given) => expression(given, resolve),
        None => Carried::No,
    }
}

pub fn expression(given: &Expression, resolve: &mut impl FnMut(&IdentifierReference) -> Option<Carried>) -> Carried {
    match given.get_inner_expression() {
        Expression::ObjectExpression(object) => {
            let mut found = Carried::No;
            for property in &object.properties {
                match property {
                    ObjectPropertyKind::ObjectProperty(property) => {
                        let key = crate::typescript::outside_transaction::things::key_name(&property.key);
                        if matches!(key, Some("transaction" | "transacting")) {
                            return Carried::Yes;
                        }
                    }
                    ObjectPropertyKind::SpreadProperty(spread) => match expression(&spread.argument, resolve) {
                        Carried::Yes => return Carried::Yes,
                        Carried::Unreadable => found = Carried::Unreadable,
                        Carried::No => {}
                    },
                }
            }
            found
        }
        Expression::Identifier(id) if id.name == "undefined" => Carried::No,
        Expression::Identifier(id) => resolve(id).unwrap_or(Carried::Unreadable),
        Expression::ArrayExpression(_) | Expression::StringLiteral(_) | Expression::NumericLiteral(_) => Carried::No,
        Expression::ConditionalExpression(choice) => {
            match (
                expression(&choice.consequent, resolve),
                expression(&choice.alternate, resolve),
            ) {
                (Carried::No, Carried::No) => Carried::No,
                _ => Carried::Unreadable,
            }
        }
        _ => Carried::Unreadable,
    }
}
