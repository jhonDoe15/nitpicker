//! What a written type or `extends` clause names.
use super::Held;
use oxc_ast::ast::{Argument, Expression, TSLiteral, TSType, TSTypeName, TSTypeReference};

/// A class that another one takes fields from.
#[derive(Clone)]
pub struct Base {
    pub name: String,
    /// The fields that are taken, when only some are: a field has to stand in each list.
    pub picked: Vec<Vec<String>>,
    pub omitted: Vec<String>,
}

impl Base {
    pub fn whole(name: &str) -> Base {
        Base {
            name: name.to_string(),
            picked: Vec::new(),
            omitted: Vec::new(),
        }
    }
}

/// The type of a parameter, as far as it matters to validation.
pub enum Form {
    /// One class, which the compiled code keeps unless the import or a null check takes it away.
    One(String),
    List(String),
    /// `Partial`, `Pick` or `Omit` of a class, with the mapped type of NestJS that does the same.
    Mapped(&'static str, Base),
    /// A type built on classes: an intersection, `Readonly` or `Required`.
    Extended(Vec<String>),
    Union(Vec<String>),
}

pub struct Written {
    pub form: Form,
    /// `null` or `undefined` stands beside it.
    pub is_nullable: bool,
}

/// The name of a type that stands alone, without arguments.
fn plain(kind: &TSType) -> Option<String> {
    match kind {
        TSType::TSTypeReference(reference) if reference.type_arguments.is_none() => match &reference.type_name {
            TSTypeName::IdentifierReference(name) => Some(name.name.to_string()),
            _ => None,
        },
        _ => None,
    }
}

pub fn held(kind: &TSType) -> Option<Held> {
    match kind {
        TSType::TSArrayType(list) => held(&list.element_type)
            .filter(|item| !item.is_list)
            .map(|item| Held { is_list: true, ..item }),
        TSType::TSParenthesizedType(inner) => held(&inner.type_annotation),
        TSType::TSUnionType(union) => {
            let mut parts = union.types.iter().filter(|part| !is_nothing(part));
            parts.next().filter(|_| parts.next().is_none()).and_then(held)
        }
        TSType::TSTypeReference(reference) => {
            let TSTypeName::IdentifierReference(name) = &reference.type_name else {
                return None;
            };
            match (&reference.type_arguments, name.name.as_str()) {
                (None, name) => Some(Held {
                    name: name.to_string(),
                    is_list: false,
                }),
                (Some(given), "Array" | "ReadonlyArray") => held(given.params.first()?)
                    .filter(|item| !item.is_list)
                    .map(|item| Held { is_list: true, ..item }),
                _ => None,
            }
        }
        _ => None,
    }
}

fn is_nothing(kind: &TSType) -> bool {
    matches!(kind, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_))
}

/// The names in `'a' | 'b'`.
fn keys(kind: &TSType) -> Option<Vec<String>> {
    match kind {
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::StringLiteral(text) => text.value.as_str().map(|key| vec![key.to_string()]),
            _ => None,
        },
        TSType::TSUnionType(union) => {
            let all: Option<Vec<Vec<String>>> = union.types.iter().map(keys).collect();
            all.map(|all| all.concat())
        }
        _ => None,
    }
}

fn built(reference: &TSTypeReference) -> Option<Form> {
    let TSTypeName::IdentifierReference(helper) = &reference.type_name else {
        return None;
    };
    let given = &reference.type_arguments.as_ref()?.params;
    let class = plain(given.first()?)?;
    let mut base = Base::whole(&class);
    match helper.name.as_str() {
        "Partial" => Some(Form::Mapped("PartialType", base)),
        "Pick" => {
            base.picked.push(keys(given.get(1)?)?);
            Some(Form::Mapped("PickType", base))
        }
        "Omit" => {
            base.omitted = keys(given.get(1)?)?;
            Some(Form::Mapped("OmitType", base))
        }
        "Readonly" | "Required" => Some(Form::Extended(vec![class])),
        _ => None,
    }
}

pub fn written(kind: &TSType) -> Option<Written> {
    let form = match kind {
        TSType::TSParenthesizedType(inner) => return written(&inner.type_annotation),
        TSType::TSUnionType(union) => {
            let parts: Vec<&TSType> = union.types.iter().filter(|part| !is_nothing(part)).collect();
            let is_nullable = parts.len() < union.types.len();
            return match parts.as_slice() {
                [one] => written(one).map(|found| Written {
                    is_nullable: found.is_nullable || is_nullable,
                    ..found
                }),
                many => {
                    let names: Option<Vec<String>> = many.iter().map(|part| plain(part)).collect();
                    names.map(|names| Written {
                        form: Form::Union(names),
                        is_nullable,
                    })
                }
            };
        }
        TSType::TSIntersectionType(both) => {
            let names: Vec<String> = both.types.iter().filter_map(plain).collect();
            Form::Extended(names)
        }
        TSType::TSTypeReference(reference) if reference.type_arguments.is_some() => match held(kind) {
            Some(list) => Form::List(list.name),
            None => built(reference)?,
        },
        other => {
            let held = held(other)?;
            if held.is_list {
                Form::List(held.name)
            } else {
                Form::One(held.name)
            }
        }
    };
    Some(Written {
        form,
        is_nullable: false,
    })
}

fn texts(list: Option<&Argument>) -> Option<Vec<String>> {
    let Expression::ArrayExpression(list) = list?.as_expression()?.get_inner_expression() else {
        return None;
    };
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
        Expression::Identifier(name) => return Some(vec![Base::whole(&name.name)]),
        Expression::CallExpression(call) => call,
        _ => return None,
    };
    let Expression::Identifier(helper) = &call.callee else {
        return None;
    };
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
            for base in &mut first {
                base.picked.push(keys.clone());
            }
            Some(first)
        }
        "OmitType" => {
            let keys = texts(call.arguments.get(1))?;
            for base in &mut first {
                base.omitted.extend(keys.iter().cloned());
            }
            Some(first)
        }
        _ => None,
    }
}
