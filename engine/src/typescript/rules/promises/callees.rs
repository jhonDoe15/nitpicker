//! `calleeCannotReject`: whether every implementation of what a call names is a catching function.
use super::catching::{FUNCTION_LIKES, is_catching, skip_outer};
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::{NodeTable, parse_handle};
use crate::typescript::types::tables::{kind as k, node_flags};

fn is_constant(table: &NodeTable, declaration: u32) -> bool {
    table.parent(declaration).is_some_and(|list| {
        table.kind(list) == k::VARIABLE_DECLARATION_LIST
            && table.flags(list) & node_flags::BLOCK_SCOPED == node_flags::CONST
    })
}

fn function_of(table: &NodeTable, declaration: u32) -> Option<u32> {
    let kind = table.kind(declaration);
    let initialized = (kind == k::VARIABLE_DECLARATION && is_constant(table, declaration))
        || kind == k::PROPERTY_DECLARATION
        || kind == k::PROPERTY_ASSIGNMENT;
    let found = if initialized {
        skip_outer(table, table.child(declaration, "initializer")?)
    } else {
        declaration
    };
    (FUNCTION_LIKES.contains(&table.kind(found)) && table.child(found, "body").is_some()).then_some(found)
}

fn implementations(types: &mut Types, callee: &str) -> Vec<String> {
    let Some((index, _, path)) = parse_handle(callee) else {
        return Vec::new();
    };
    let Some(table) = types.table_of(path) else {
        return Vec::new();
    };
    let mut declarations = None;
    let named = match table.kind(index) {
        k::PROPERTY_ACCESS_EXPRESSION => table.child(index, "name"),
        k::ELEMENT_ACCESS_EXPRESSION => {
            let written = table.child(index, "argumentExpression");
            let key = written.map(|key| skip_outer(&table, key)).filter(|key| {
                matches!(
                    table.kind(*key),
                    k::STRING_LITERAL | k::NO_SUBSTITUTION_TEMPLATE_LITERAL
                )
            });
            if let Some((key, object)) = key.zip(table.child(index, "expression")) {
                let found = (Some(key) == written)
                    .then(|| types.declarations_at(&table.handle(key, path)))
                    .filter(|found| !found.is_empty());
                declarations = found.or_else(|| {
                    table
                        .text(key)
                        .map(|name| types.property_declarations_at(&table.handle(object, path), &name))
                });
            }
            key
        }
        _ => None,
    }
    .unwrap_or(index);
    let declarations = declarations.unwrap_or_else(|| types.declarations_at(&table.handle(named, path)));
    let mut found = Vec::new();
    for declaration in declarations {
        let Some((at, _, file)) = parse_handle(&declaration) else {
            continue;
        };
        if is_declaration_file(file) {
            continue;
        }
        let Some(table) = types.table_of(file) else { continue };
        if let Some(function) = function_of(&table, at) {
            found.push(table.handle(function, file));
        }
    }
    found
}

pub fn cannot_reject(types: &mut Types, callee: &str) -> bool {
    let Some((index, _, path)) = parse_handle(callee) else {
        return false;
    };
    let Some(table) = types.table_of(path) else {
        return false;
    };
    let inner = skip_outer(&table, index);
    let handle = table.handle(inner, path);
    if matches!(table.kind(inner), k::ARROW_FUNCTION | k::FUNCTION_EXPRESSION) {
        return is_catching(types, &handle);
    }
    let found = implementations(types, &handle);
    !found.is_empty() && found.iter().all(|function| is_catching(types, function))
}
