use crate::typescript::syntax::key_name;
use oxc_ast::ast::{
    Argument, CallExpression, ConditionalExpression, Expression, IdentifierReference, ObjectExpression,
    ObjectPropertyKind,
};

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

pub fn carried(call: &CallExpression, index: usize, resolve: &mut Resolve) -> Carried {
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

type Resolve<'r> = dyn FnMut(&IdentifierReference) -> Option<Carried> + 'r;

fn held(property: &ObjectPropertyKind, resolve: &mut Resolve) -> Carried {
    match property {
        ObjectPropertyKind::ObjectProperty(property) => {
            let key = key_name(&property.key);
            match key.as_deref() {
                Some("transaction" | "transacting") => Carried::Yes,
                _ => Carried::No,
            }
        }
        ObjectPropertyKind::SpreadProperty(spread) => expression(&spread.argument, resolve),
    }
}

fn object(found: &ObjectExpression, resolve: &mut Resolve) -> Carried {
    let mut carried = Carried::No;
    for property in &found.properties {
        match held(property, resolve) {
            Carried::Yes => return Carried::Yes,
            Carried::Unreadable => carried = Carried::Unreadable,
            Carried::No => {}
        }
    }
    carried
}

fn choice(found: &ConditionalExpression, resolve: &mut Resolve) -> Carried {
    let consequent = expression(&found.consequent, resolve);
    match (consequent, expression(&found.alternate, resolve)) {
        (Carried::No, Carried::No) => Carried::No,
        _ => Carried::Unreadable,
    }
}

pub fn expression(given: &Expression, resolve: &mut Resolve) -> Carried {
    match given.get_inner_expression() {
        Expression::ObjectExpression(found) => object(found, resolve),
        Expression::Identifier(id) if id.name == "undefined" => Carried::No,
        Expression::Identifier(id) => resolve(id).unwrap_or(Carried::Unreadable),
        Expression::ArrayExpression(_) | Expression::StringLiteral(_) | Expression::NumericLiteral(_) => Carried::No,
        Expression::ConditionalExpression(found) => choice(found, resolve),
        _ => Carried::Unreadable,
    }
}
