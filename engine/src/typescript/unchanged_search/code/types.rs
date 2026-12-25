//! The written types that matter here: is it a list, does it spell out its keys or values, and is it plain text.
use oxc_ast::ast::{PropertyKey, TSLiteral, TSSignature, TSTupleElement, TSType, TSTypeName, TSTypeOperatorOperator};

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    /// Text, a number, a flag or nothing.
    Plain,
    /// One written value.
    Literal,
    List(Box<Type>),
    Tuple(Vec<Type>),
    Shape {
        members: Vec<(String, Type)>,
        index: Option<Box<Type>>,
    },
    /// `Record<keys, value>` and mapped types.
    Record(Box<Type>, Box<Type>),
    Named(String, Vec<Type>),
    Union(Vec<Type>),
    Both(Vec<Type>),
    KeysOf(Box<Type>),
    MemberOf(Box<Type>, Box<Type>),
    /// `typeof value`.
    Of(String),
    Function(Box<Type>),
    /// An object of a class, by the number the class has in its module.
    Instance(usize),
    Enum,
    Unknown,
}

#[derive(Debug)]
pub enum Declared {
    Alias(Type),
    Interface { shape: Type, extends: Vec<Type> },
    Enum,
    Class(usize),
}

pub fn key_name(key: &PropertyKey) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(name) => Some(name.name.to_string()),
        PropertyKey::PrivateIdentifier(name) => Some(format!("#{}", name.name)),
        PropertyKey::StringLiteral(text) => text.value.as_str().map(str::to_string),
        PropertyKey::NumericLiteral(number) => Some(number.value.to_string()),
        _ => None,
    }
}

pub fn shape(signatures: &[TSSignature]) -> Type {
    let (mut members, mut index) = (Vec::new(), None);
    for signature in signatures {
        match signature {
            TSSignature::TSPropertySignature(property) => {
                let written = property
                    .type_annotation
                    .as_ref()
                    .map(|written| read(&written.type_annotation));
                if let Some(name) = key_name(&property.key) {
                    members.push((name, written.unwrap_or(Type::Unknown)));
                }
            }
            TSSignature::TSMethodSignature(method) => {
                let back = method
                    .return_type
                    .as_ref()
                    .map(|written| read(&written.type_annotation));
                if let Some(name) = key_name(&method.key) {
                    members.push((name, Type::Function(Box::new(back.unwrap_or(Type::Unknown)))));
                }
            }
            TSSignature::TSIndexSignature(signature) => {
                index = Some(Box::new(read(&signature.type_annotation.type_annotation)));
            }
            _ => {}
        }
    }
    Type::Shape { members, index }
}

pub fn name_of(name: &TSTypeName) -> String {
    match name {
        TSTypeName::IdentifierReference(name) => name.name.to_string(),
        TSTypeName::QualifiedName(name) => format!("{}.{}", name_of(&name.left), name.right.name),
        TSTypeName::ThisExpression(_) => "this".to_string(),
    }
}

fn tuple_part(element: &TSTupleElement) -> Option<Type> {
    match element {
        TSTupleElement::TSRestType(_) => None,
        TSTupleElement::TSOptionalType(optional) => Some(read(&optional.type_annotation)),
        TSTupleElement::TSNamedTupleMember(member) => tuple_part(&member.element_type),
        other => other.as_ts_type().map(read),
    }
}

pub fn read(written: &TSType) -> Type {
    match written {
        TSType::TSStringKeyword(_)
        | TSType::TSNumberKeyword(_)
        | TSType::TSBooleanKeyword(_)
        | TSType::TSBigIntKeyword(_)
        | TSType::TSNullKeyword(_)
        | TSType::TSUndefinedKeyword(_)
        | TSType::TSVoidKeyword(_)
        | TSType::TSSymbolKeyword(_)
        | TSType::TSTypePredicate(_)
        | TSType::TSTemplateLiteralType(_) => Type::Plain,
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::TemplateLiteral(_) => Type::Plain,
            _ => Type::Literal,
        },
        TSType::TSArrayType(list) => Type::List(Box::new(read(&list.element_type))),
        TSType::TSTupleType(tuple) => match tuple.element_types.iter().map(tuple_part).collect::<Option<Vec<_>>>() {
            Some(parts) => Type::Tuple(parts),
            None => Type::List(Box::new(Type::Unknown)),
        },
        TSType::TSTypeLiteral(literal) => shape(&literal.members),
        TSType::TSUnionType(union) => Type::Union(union.types.iter().map(read).collect()),
        TSType::TSIntersectionType(both) => Type::Both(both.types.iter().map(read).collect()),
        TSType::TSParenthesizedType(inner) => read(&inner.type_annotation),
        TSType::TSTypeOperatorType(operator) => match operator.operator {
            TSTypeOperatorOperator::Keyof => Type::KeysOf(Box::new(read(&operator.type_annotation))),
            _ => read(&operator.type_annotation),
        },
        TSType::TSIndexedAccessType(access) => {
            Type::MemberOf(Box::new(read(&access.object_type)), Box::new(read(&access.index_type)))
        }
        TSType::TSMappedType(mapped) => {
            let value = mapped.type_annotation.as_ref().map_or(Type::Unknown, read);
            Type::Record(Box::new(read(&mapped.constraint)), Box::new(value))
        }
        TSType::TSFunctionType(function) => Type::Function(Box::new(read(&function.return_type.type_annotation))),
        TSType::TSTypeQuery(query) => query
            .expr_name
            .as_ts_type_name()
            .map_or(Type::Unknown, |name| Type::Of(name_of(name))),
        TSType::TSTypeReference(reference) => {
            let given = reference
                .type_arguments
                .iter()
                .flat_map(|given| given.params.iter().map(read))
                .collect();
            Type::Named(name_of(&reference.type_name), given)
        }
        _ => Type::Unknown,
    }
}
