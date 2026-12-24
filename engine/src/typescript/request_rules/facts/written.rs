//! What a written type or `extends` clause names.
use super::Held;
use oxc_ast::ast::{Argument, Expression, TSType, TSTypeName};

/// A class that another one takes fields from.
#[derive(Clone)]
pub struct Base {
    pub name: String,
    /// The fields that are taken, when only some are: a field has to stand in each list.
    pub picked: Vec<Vec<String>>,
    pub omitted: Vec<String>,
}

pub fn held(kind: &TSType) -> Option<Held> {
    match kind {
        TSType::TSArrayType(list) => {
            held(&list.element_type).filter(|item| !item.is_list).map(|item| Held { is_list: true, ..item })
        }
        TSType::TSParenthesizedType(inner) => held(&inner.type_annotation),
        TSType::TSUnionType(union) => {
            let mut parts = union
                .types
                .iter()
                .filter(|part| !matches!(part, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_)));
            parts.next().filter(|_| parts.next().is_none()).and_then(held)
        }
        TSType::TSTypeReference(reference) => {
            let TSTypeName::IdentifierReference(name) = &reference.type_name else { return None };
            match (&reference.type_arguments, name.name.as_str()) {
                (None, name) => Some(Held { name: name.to_string(), is_list: false }),
                (Some(given), "Array" | "ReadonlyArray") => {
                    held(given.params.first()?).filter(|item| !item.is_list).map(|item| Held { is_list: true, ..item })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn texts(list: Option<&Argument>) -> Option<Vec<String>> {
    let Expression::ArrayExpression(list) = list?.as_expression()?.get_inner_expression() else { return None };
    list.elements
        .iter()
        .map(|item| match item.as_expression()?.get_inner_expression() {
            Expression::StringLiteral(text) => text.value.as_str().map(String::from),
            _ => None,
        })
        .collect()
}

/// The classes an `extends` clause takes fields from, or none when it is not one of the forms that say which.
pub fn bases(expression: &Expression) -> Option<Vec<Base>> {
    let call = match expression.get_inner_expression() {
        Expression::Identifier(name) => {
            return Some(vec![Base { name: name.name.to_string(), picked: Vec::new(), omitted: Vec::new() }]);
        }
        Expression::CallExpression(call) => call,
        _ => return None,
    };
    let Expression::Identifier(helper) = &call.callee else { return None };
    let given = |argument: &Argument| bases(argument.as_expression()?);
    let mut first = call.arguments.first().and_then(given)?;
    match helper.name.as_str() {
        "PartialType" => Some(first),
        "IntersectionType" => {
            let all: Option<Vec<Vec<Base>>> = call.arguments.iter().map(given).collect();
            all.map(|all| all.into_iter().flatten().collect())
        }
        "PickType" => {
            let keys = texts(call.arguments.get(1))?;
            first.iter_mut().for_each(|base| base.picked.push(keys.clone()));
            Some(first)
        }
        "OmitType" => {
            let keys = texts(call.arguments.get(1))?;
            first.iter_mut().for_each(|base| base.omitted.extend(keys.iter().cloned()));
            Some(first)
        }
        _ => None,
    }
}
