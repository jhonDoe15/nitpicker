//! Names in documentation comments whose meaning lies outside the comment: a value of another file named as a
//! type, and a type definition that only names a generic alias.
use super::syntax::{T, own_text};
use super::{At, Cx, Found, documented::is_script};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::{kind as K, symbol_flags};
use std::collections::{HashMap, HashSet};

const TYPE: u32 = symbol_flags::CLASS
    | symbol_flags::INTERFACE
    | symbol_flags::CONST_ENUM
    | symbol_flags::REGULAR_ENUM
    | symbol_flags::ENUM_MEMBER
    | symbol_flags::TYPE_LITERAL
    | symbol_flags::TYPE_PARAMETER
    | symbol_flags::TYPE_ALIAS;

/// Generic aliases of the library that both compilers replace by what they stand for.
const TRANSPARENT: [&str; 6] = [
    "Awaited",
    "Exclude",
    "InstanceType",
    "Partial",
    "Readonly",
    "ReturnType",
];

const IMPORTS: &[u32] = &[K::IMPORT_SPECIFIER, K::IMPORT_CLAUSE, K::NAMESPACE_IMPORT];
const DECLARATIONS: &[u32] = &[K::VARIABLE_DECLARATION, K::FUNCTION_DECLARATION, K::CLASS_DECLARATION];

fn names_given_by(t: T, kinds: &[u32]) -> HashMap<String, u32> {
    let named = (ROOT..t.count()).filter(|node| kinds.contains(&t.kind(*node)));
    named
        .filter_map(|node| t.child(node, "name"))
        .map(|name| (own_text(t, name), name))
        .collect()
}

/// The name a type is given by: `Cart`, `models.Cart` or the last part of `import('./models').Cart`.
fn named_by(t: T, kind: u32) -> Option<u32> {
    match t.kind(kind) {
        K::TYPE_REFERENCE => t.child(kind, "typeName"),
        K::IMPORT_TYPE if !t.node_text(kind).starts_with("typeof") => t.child(kind, "qualifier"),
        _ => None,
    }
}

/// What a comment names outside its own file: the node to ask the compiler about, and the module or namespace
/// it is a member of.
struct Outside {
    name: u32,
    container: Option<u32>,
}

/// For a plain name that is the import, because a value is not found where a type is expected.
fn outside(t: T, imports: &HashMap<String, u32>, declared: &HashMap<String, u32>, kind: u32) -> Option<Outside> {
    let name = named_by(t, kind)?;
    let last = t.child(name, "right").unwrap_or(name);
    if t.kind(kind) == K::IMPORT_TYPE {
        return Some(Outside {
            name: last,
            container: t
                .child(kind, "argument")
                .and_then(|argument| t.child(argument, "literal")),
        });
    }
    let first = std::iter::successors(Some(name), |name| t.child(*name, "left")).last()?;
    let import = imports.get(t.node_text(first)).copied();
    if first == name {
        return import.map(|name| Outside { name, container: None });
    }
    Some(Outside {
        name: last,
        container: import.or_else(|| declared.get(t.node_text(first)).copied()),
    })
}

/// What a name stands for: `None` when the compiler does not find it.
fn found_flags(cx: &mut Cx, at: At) -> Found<Option<u32>> {
    let symbol = cx.symbol(at)?;
    let symbol = cx.follow(symbol)?.filter(|symbol| !symbol.declarations.is_empty());
    Ok(symbol.map(|symbol| symbol.flags))
}

/// The JavaScript compiler takes the name of a value for the type of that value, TypeScript 7 does not know it.
/// A name from a module that is not installed, or from a namespace that nothing declares, is unknown to both.
fn names_value(cx: &mut Cx, t: T, file: u32) -> Found<bool> {
    let (imports, declared) = (names_given_by(t, IMPORTS), names_given_by(t, DECLARATIONS));
    let mut seen = HashSet::new();
    for kind in ROOT..t.count() {
        let Some(outside) = outside(t, &imports, &declared, kind).filter(|_| seen.insert(t.node_text(kind))) else {
            continue;
        };
        let is_value = match (
            found_flags(
                cx,
                At {
                    file,
                    node: outside.name,
                },
            )?,
            outside.container,
        ) {
            (Some(flags), _) => flags & TYPE == symbol_flags::NONE,
            (None, Some(container)) => found_flags(cx, At { file, node: container })?.is_some(),
            (None, None) => false,
        };
        if is_value {
            return Ok(true);
        }
    }
    Ok(false)
}

fn defined_type(t: T, typedef: u32) -> Option<u32> {
    let mut kind = t
        .child(typedef, "typeExpression")
        .and_then(|expression| t.children(expression).next())?;
    while t.kind(kind) == K::PARENTHESIZED_TYPE {
        kind = t.children(kind).next()?;
    }
    Some(kind)
}

/// `@typedef {Record<string, number>} Prices`: the JavaScript compiler keeps calling the type `Record`.
fn names_generic_alias(cx: &mut Cx, t: T, file: u32) -> Found<bool> {
    for typedef in (ROOT..t.count()).filter(|node| t.kind(*node) == K::JS_DOC_TYPEDEF_TAG) {
        let name = defined_type(t, typedef)
            .filter(|kind| t.has_list(*kind, "typeArguments"))
            .and_then(|kind| named_by(t, kind));
        let Some(name) = name.filter(|name| !TRANSPARENT.contains(&t.node_text(*name))) else {
            continue;
        };
        let last = t.child(name, "right").unwrap_or(name);
        let symbol = cx.symbol(At { file, node: last })?;
        let Some(symbol) = cx
            .follow(symbol)?
            .filter(|symbol| symbol.flags & symbol_flags::TYPE_ALIAS != 0)
        else {
            continue;
        };
        if cx
            .declarations(Some(&symbol))?
            .iter()
            .any(|declaration| !is_script(cx.path(declaration.file)))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn differ(cx: &mut Cx, t: T, file: u32) -> Found<bool> {
    Ok(names_value(cx, t, file)? || names_generic_alias(cx, t, file)?)
}
