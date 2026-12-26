//! Everything that a union of texts can hold.
use oxc_ast::ast::{Expression, TSLiteral, TSType, TSTypeName, TSTypeQueryExprName};
use std::collections::BTreeMap;

/// The texts of a list: `['open', 'paid'] as const`, `z.enum(['open', 'paid'])`.
pub fn listed(value: &Expression) -> Option<Vec<String>> {
    match value.get_inner_expression() {
        Expression::ArrayExpression(list) => {
            let texts = list
                .elements
                .iter()
                .map(|each| match each.as_expression()?.get_inner_expression() {
                    Expression::StringLiteral(text) => text.value.as_str().map(str::to_string),
                    _ => None,
                });
            texts.collect()
        }
        Expression::CallExpression(call) => match call.callee.get_inner_expression() {
            Expression::StaticMemberExpression(member) if member.property.name == "enum" => {
                listed(call.arguments.first()?.as_expression()?)
            }
            _ => None,
        },
        _ => None,
    }
}

fn type_name<'n>(name: &'n TSTypeName) -> Option<&'n str> {
    match name {
        TSTypeName::IdentifierReference(name) => Some(name.name.as_str()),
        _ => None,
    }
}

pub type Known = BTreeMap<String, Vec<String>>;

/// Everything a union of texts can hold, or nothing when part of it cannot be read here.
pub fn union(value: &TSType, lists: &Known, sets: &Known) -> Option<Vec<String>> {
    match value {
        TSType::TSParenthesizedType(inner) => union(&inner.type_annotation, lists, sets),
        TSType::TSUnionType(all) => {
            let mut members = Vec::new();
            for each in &all.types {
                members.extend(union(each, lists, sets)?);
            }
            Some(members)
        }
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::StringLiteral(text) => Some(vec![text.value.as_str()?.to_string()]),
            _ => None,
        },
        TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_) => Some(Vec::new()),
        TSType::TSIndexedAccessType(access) if matches!(access.index_type, TSType::TSNumberKeyword(_)) => {
            queried(&access.object_type, lists)
        }
        TSType::TSTypeReference(named) => {
            let inferred = match &named.type_name {
                TSTypeName::QualifiedName(name) => name.right.name == "infer",
                _ => false,
            };
            match (inferred, &named.type_arguments) {
                (true, Some(given)) => queried(given.params.first()?, lists),
                (false, None) => sets.get(type_name(&named.type_name)?).cloned(),
                _ => None,
            }
        }
        _ => None,
    }
}

fn queried(value: &TSType, lists: &Known) -> Option<Vec<String>> {
    match value {
        TSType::TSParenthesizedType(inner) => queried(&inner.type_annotation, lists),
        TSType::TSTypeQuery(query) => match &query.expr_name {
            TSTypeQueryExprName::IdentifierReference(name) => lists.get(name.name.as_str()).cloned(),
            _ => None,
        },
        _ => None,
    }
}
