//! Types a JavaScript file declares in documentation comments. The Node check reads a parameter's type from
//! `@param` or `@type` and a function's return type from `@returns`; TypeScript 7 puts the same types in the
//! tree as reparsed nodes. Both compilers read nearly every comment alike. A file is left to the Node check
//! only when it has one of the few forms they read differently, which this module names.
use super::documented_functions::{
    documents_rest, gives_parameters_alike, has_literal_callback, has_optional_function,
};
use super::syntax::{T, expression, heritage_clauses, is_class_like, own_text, unwrap};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;

/// Places of a `@type` tag that give both compilers the same types. Above a function declaration, for one,
/// the JavaScript compiler takes the function's signature from the tag and TypeScript 7 does not.
const TYPED_PLACES: &[u32] = &[
    K::VARIABLE_STATEMENT,
    K::VARIABLE_DECLARATION,
    K::PARAMETER,
    K::PROPERTY_DECLARATION,
    K::PROPERTY_ASSIGNMENT,
    K::METHOD_DECLARATION,
    K::PARENTHESIZED_EXPRESSION,
    K::EXPRESSION_STATEMENT,
    K::EXPORT_ASSIGNMENT,
    K::RETURN_STATEMENT,
];

fn is_shared(t: T, host: u32) -> bool {
    t.kind(host) == K::VARIABLE_STATEMENT
        && t.child(host, "declarationList")
            .is_some_and(|list| t.listed(list, "declarations").len() > 1)
}

/// Whether the tag's place gives its type to the same nodes in both compilers. A comment above
/// `const a = 1, b = 2` stands for every declarator in the Node check, and only for the first in TypeScript 7.
fn is_placed_alike(t: T, tag: u32) -> bool {
    let host = t.parent(tag).and_then(|comment| t.parent(comment)).unwrap_or(ROOT);
    let is_checked = || {
        t.parent(tag).is_some_and(|comment| {
            t.children(comment)
                .any(|other| t.kind(other) == K::JS_DOC_SATISFIES_TAG)
        })
    };
    match t.kind(tag) {
        K::JS_DOC_PARAMETER_TAG if t.child(tag, "name").is_none_or(|name| t.node_text(name).is_empty()) => false,
        K::JS_DOC_TYPE_TAG if is_checked() => false,
        K::JS_DOC_TYPE_TAG => TYPED_PLACES.contains(&t.kind(host)) && !is_shared(t, host),
        K::JS_DOC_PARAMETER_TAG | K::JS_DOC_RETURN_TAG => !is_shared(t, host),
        _ => true,
    }
}

/// `@enum`, which TypeScript 7 does not know, or `@extends {Base}` above a class that extends another name.
fn is_other_tag(t: T, tag: u32) -> bool {
    match t.kind(tag) {
        K::JS_DOC_UNKNOWN_TAG => t.child(tag, "tagName").is_some_and(|name| t.node_text(name) == "enum"),
        K::JS_DOC_AUGMENTS_TAG => {
            let named = t
                .child(tag, "className")
                .map(|class| t.node_text(class).split('<').next().unwrap_or_default().trim());
            let class = t.parent(tag).and_then(|comment| t.parent(comment)).unwrap_or(ROOT);
            let extended = heritage_clauses(t, class)
                .into_iter()
                .filter(|(implements, _)| !implements)
                .flat_map(|(_, types)| types)
                .next();
            extended
                .and_then(|clause| expression(t, clause))
                .is_some_and(|parent| Some(t.node_text(parent)) != named)
        }
        _ => false,
    }
}

/// Whether the braces hold nothing but the type: the compilers recover differently from text such as
/// `{Cart @x}` or `{string==}`.
fn is_whole(t: T, expression: u32) -> bool {
    let Some(kind) = t.children(expression).next() else {
        return true;
    };
    let rest = t.source().slice(t.end(kind), t.end(expression));
    rest.chars()
        .filter(|part| !part.is_whitespace() && *part != '*')
        .eq(['}'])
        || !t.node_text(expression).starts_with('{')
}

/// `function(string): number` and `Object<string, number>` are types of their own in the JavaScript
/// compiler, which also reads `NaN` and `Infinity` as numbers. TypeScript 7 takes them all for names.
fn is_renamed(t: T, reference: u32) -> bool {
    let name = t
        .child(reference, "typeName")
        .filter(|name| t.kind(*name) == K::IDENTIFIER)
        .and_then(|name| t.text(name));
    match name.as_deref() {
        Some("function") => t
            .source()
            .slice(t.end(reference), t.end(ROOT))
            .trim_start()
            .starts_with('('),
        Some("Object") => t.has_list(reference, "typeArguments"),
        Some("NaN" | "Infinity" | "globalThis") => true,
        _ => false,
    }
}

/// The names a file gives to values and not to types. The JavaScript compiler takes such a name in a comment
/// for the type of the value, TypeScript 7 does not know it.
fn value_names(t: T) -> HashSet<String> {
    let mut values = HashSet::new();
    let mut types = HashSet::new();
    for node in ROOT..t.count() {
        let Some(name) = t
            .child(node, "name")
            .filter(|name| t.kind(*name) == K::IDENTIFIER)
            .map(|name| own_text(t, name))
        else {
            continue;
        };
        let value = t.child(node, "initializer").map(|value| unwrap(t, value));
        match t.kind(node) {
            K::FUNCTION_DECLARATION | K::PARAMETER | K::BINDING_ELEMENT => values.insert(name),
            K::VARIABLE_DECLARATION if !value.is_some_and(|value| is_class_like(t.kind(value))) => values.insert(name),
            K::VARIABLE_DECLARATION
            | K::CLASS_DECLARATION
            | K::IMPORT_SPECIFIER
            | K::IMPORT_CLAUSE
            | K::NAMESPACE_IMPORT => types.insert(name),
            K::JS_DOC_TYPEDEF_TAG | K::JS_DOC_CALLBACK_TAG | K::TYPE_PARAMETER => types.insert(name),
            _ => false,
        };
    }
    values.retain(|name| !types.contains(name));
    values
}

/// `import('./cart')['total']`, which names a value the way a type is named.
fn is_member_of_import(t: T, kind: u32) -> bool {
    t.child(kind, "objectType")
        .is_some_and(|object| t.kind(object) == K::IMPORT_TYPE && !t.node_text(object).starts_with("typeof"))
}

/// The function named in `@param {ReturnType<measure>} options.size`, without the `typeof` it needs. The
/// parameter itself has no type in the facts, so only what the function returns can matter.
pub fn function_in_options(t: T, reference: u32) -> Option<u32> {
    let name = Some(reference)
        .filter(|node| t.kind(*node) == K::TYPE_REFERENCE && !t.has_list(*node, "typeArguments"))
        .and_then(|node| t.child(node, "typeName"))?;
    let outer = t.parent(reference).filter(|outer| {
        t.kind(*outer) == K::TYPE_REFERENCE
            && t.child(*outer, "typeName")
                .is_some_and(|name| t.node_text(name) == "ReturnType")
    })?;
    let tag = t
        .parent(outer)
        .and_then(|expression| t.parent(expression))
        .filter(|tag| t.kind(*tag) == K::JS_DOC_PARAMETER_TAG)?;
    let host = std::iter::successors(t.parent(tag), |above| t.parent(*above))
        .find(|above| !(K::FIRST_JS_DOC_NODE..=K::LAST_JS_DOC_NODE).contains(&t.kind(*above)))?;
    let is_option = t.parent(tag).is_some_and(|list| t.kind(list) == K::JS_DOC_TYPE_LITERAL);
    let has_defaults = t
        .listed(host, "parameters")
        .into_iter()
        .any(|parameter| t.child(parameter, "initializer").is_some());
    if !is_option || has_defaults || t.kind(host) != K::FUNCTION_DECLARATION {
        return None;
    }
    (ROOT..t.count()).find(|node| {
        t.kind(*node) == K::FUNCTION_DECLARATION
            && t.child(*node, "name")
                .is_some_and(|declared| t.node_text(declared) == t.node_text(name))
    })
}

/// What a file's comments are read against.
struct Reading {
    implicit_any: bool,
    values: HashSet<String>,
}

impl Reading {
    fn names_value(&self, t: T, reference: u32) -> bool {
        t.child(reference, "typeName")
            .is_some_and(|name| self.values.contains(t.node_text(name)))
    }

    fn is_alike(&self, t: T, node: u32) -> bool {
        let alike = match t.kind(node) {
            K::JS_DOC_TYPE_EXPRESSION => is_whole(t, node),
            K::JS_DOC_VARIADIC_TYPE => documents_rest(t, node),
            K::JS_DOC_NULLABLE_TYPE => !is_unclear_nullable(t, node),
            K::IMPORT_TYPE => t.child(node, "qualifier").is_some() || t.node_text(node).starts_with("typeof"),
            K::OBJECT_KEYWORD => !self.implicit_any,
            K::TYPE_OPERATOR => !t.node_text(node).starts_with("unique"),
            K::INDEXED_ACCESS_TYPE => !is_member_of_import(t, node),
            K::TYPE_REFERENCE => {
                !is_renamed(t, node) && (!self.names_value(t, node) || function_in_options(t, node).is_some())
            }
            _ => true,
        };
        alike && t.children(node).all(|child| self.is_alike(t, child))
    }
}

/// `@typedef {Object[]} Carts` with properties: a list only in the JavaScript compiler.
fn defines_list(t: T, typedef: u32) -> bool {
    let text = t
        .parent(typedef)
        .map(|comment| t.node_text(comment))
        .unwrap_or_default();
    let lists = |tag: &str| {
        let kind = tag.split_once('{').and_then(|(_, kind)| kind.split_once('}'));
        kind.is_some_and(|(kind, _)| kind.replace(char::is_whitespace, "").eq_ignore_ascii_case("object[]"))
    };
    text.contains("@prop") && text.split("@typedef").skip(1).any(lists)
}

/// `?Cart & Named`, or `?Cart | string` inside a type definition: the compilers disagree on what the `?` covers.
fn is_unclear_nullable(t: T, node: u32) -> bool {
    let is_defined = std::iter::successors(t.parent(node), |above| t.parent(*above)).any(|above| {
        matches!(
            t.kind(above),
            K::JS_DOC_TYPEDEF_TAG | K::JS_DOC_CALLBACK_TAG | K::JS_DOC_PROPERTY_TAG
        )
    });
    let is_joined = |kind: u32| t.kind(kind) == K::INTERSECTION_TYPE || (is_defined && t.kind(kind) == K::UNION_TYPE);
    t.parent(node).is_some_and(is_joined) || t.children(node).any(is_joined)
}

/// Whether the two compilers read every type the file declares in documentation comments alike. Where
/// implicit `any` is allowed, the JavaScript compiler reads a documented `object` as `any`.
pub fn reads_documented_types_alike(t: T, implicit_any: bool) -> bool {
    let reading = Reading {
        implicit_any,
        values: value_names(t),
    };
    (ROOT..t.count()).all(|node| match t.kind(node) {
        K::JS_DOC_TYPE_EXPRESSION => {
            t.parent(node).is_none_or(|tag| is_placed_alike(t, tag)) && reading.is_alike(t, node)
        }
        K::JS_DOC_TYPEDEF_TAG => !defines_list(t, node),
        K::JS_DOC => gives_parameters_alike(t, node),
        K::PARAMETER => !has_optional_function(t, node) && !has_literal_callback(t, node),
        _ => !is_other_tag(t, node),
    })
}

pub fn is_script(path: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|extension| path.ends_with(extension))
}
