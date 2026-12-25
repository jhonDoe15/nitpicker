//! Types a JavaScript file declares in documentation comments. The Node check reads a parameter's type from
//! `@param` or `@type` and a function's return type from `@returns`; TypeScript 7 puts the same types in the
//! tree as reparsed nodes. Both compilers read nearly every comment alike. A file is left to the Node check
//! only when it has one of the few forms they read differently, which this module names.
use super::syntax::{T, expression, heritage_clauses, is_class_like, is_closure, own_text, unwrap};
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

/// `@param {...string} names` for the parameter `...names`. For any other parameter the JavaScript compiler
/// makes the type an array.
fn documents_rest(t: T, variadic: u32) -> bool {
    let tag = t
        .parent(variadic)
        .filter(|outer| t.kind(*outer) == K::JS_DOC_TYPE_EXPRESSION)
        .and_then(|expression| t.parent(expression));
    let Some(name) = tag
        .filter(|tag| t.kind(*tag) == K::JS_DOC_PARAMETER_TAG)
        .and_then(|tag| t.child(tag, "name"))
    else {
        return false;
    };
    let Some(host) = tag.and_then(|tag| t.parent(tag)).and_then(|comment| t.parent(comment)) else {
        return false;
    };
    let function = (host..t.count())
        .take_while(|node| t.pos(*node) < t.end(host))
        .find(|node| is_closure(t.kind(*node)));
    let parameters = function
        .map(|function| t.listed(function, "parameters"))
        .unwrap_or_default();
    parameters.into_iter().any(|parameter| {
        t.child(parameter, "dotDotDotToken").is_some()
            && t.child(parameter, "name")
                .is_some_and(|rest| t.node_text(rest) == t.node_text(name))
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

/// `({ notify = () => false } = {}) => ...`: the JavaScript compiler takes the inner default for a function that
/// returns any boolean, TypeScript 7 for one that returns `false`.
fn has_literal_callback(t: T, parameter: u32) -> bool {
    let is_pattern = t
        .child(parameter, "name")
        .is_some_and(|name| matches!(t.kind(name), K::OBJECT_BINDING_PATTERN | K::ARRAY_BINDING_PATTERN));
    if !is_pattern || t.child(parameter, "initializer").is_none() || t.documented_child(parameter, "type").is_some() {
        return false;
    }
    (parameter..t.count())
        .take_while(|node| t.pos(*node) < t.end(parameter))
        .any(|node| match t.kind(node) {
            K::ARROW_FUNCTION => t.child(node, "body").is_some_and(|body| is_literal(t, body)),
            K::RETURN_STATEMENT => expression(t, node).is_some_and(|value| is_literal(t, value)),
            _ => false,
        })
}

fn is_literal(t: T, node: u32) -> bool {
    let value = unwrap(t, node);
    match t.kind(value) {
        K::PREFIX_UNARY_EXPRESSION => t.child(value, "operand").is_some_and(|operand| is_literal(t, operand)),
        kind => matches!(
            kind,
            K::TRUE_KEYWORD
                | K::FALSE_KEYWORD
                | K::STRING_LITERAL
                | K::NUMERIC_LITERAL
                | K::BIG_INT_LITERAL
                | K::NO_SUBSTITUTION_TEMPLATE_LITERAL
                | K::TEMPLATE_EXPRESSION
        ),
    }
}

/// `@param {() => void} [options.close]`, an optional function in the options of a parameter that has a
/// default value: the JavaScript compiler puts the function type in parentheses, which shows in the facts.
fn has_optional_function(t: T, parameter: u32) -> bool {
    let made = t.documented_child(parameter, "type").filter(|kind| {
        is_made_from_tags(t, *kind) && (t.child(parameter, "initializer").is_some() || is_argument(t, parameter))
    });
    let Some(made) = made else { return false };
    let inside = |node: &u32| std::iter::successors(Some(*node), |above| t.parent(*above)).any(|above| above == made);
    (made..t.count())
        .take_while(inside)
        .filter(|node| t.kind(*node) == K::PROPERTY_SIGNATURE && t.documented_child(*node, "postfixToken").is_some())
        .any(|property| {
            t.documented_child(property, "type")
                .is_some_and(|kind| is_function_type(t, kind))
        })
}

fn is_function_type(t: T, kind: u32) -> bool {
    match t.kind(kind) {
        K::FUNCTION_TYPE | K::CONSTRUCTOR_TYPE => true,
        K::PARENTHESIZED_TYPE => t.children(kind).any(|inner| is_function_type(t, inner)),
        K::TYPE_LITERAL => t
            .listed(kind, "members")
            .into_iter()
            .any(|member| t.kind(member) == K::CALL_SIGNATURE),
        _ => false,
    }
}

fn is_argument(t: T, parameter: u32) -> bool {
    t.parent(parameter)
        .and_then(|function| t.parent(function))
        .is_some_and(|parent| t.kind(parent) == K::CALL_EXPRESSION)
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
        K::PARAMETER => !has_optional_function(t, node) && !has_literal_callback(t, node),
        _ => !is_other_tag(t, node),
    })
}

pub fn is_script(path: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|extension| path.ends_with(extension))
}

/// Whether TypeScript 7 made the type from a list of tags such as `@param {string} options.name`. The Node
/// check knows no type for such a parameter.
fn is_made_from_tags(t: T, kind: u32) -> bool {
    t.node_text(kind).starts_with('@')
}

/// The return type inside the function type documented for the variable or default export a function is
/// the value of, as in `/** @type {(cart: Cart) => string} */ const label = (cart) => cart.name`.
fn return_type_of_value(t: T, function: u32) -> Option<u32> {
    let holder = Some(function)
        .filter(|_| matches!(t.kind(function), K::ARROW_FUNCTION | K::FUNCTION_EXPRESSION))
        .and_then(|function| t.parent(function));
    let kind = t.documented_child(
        holder.filter(|holder| matches!(t.kind(*holder), K::VARIABLE_DECLARATION | K::EXPORT_ASSIGNMENT))?,
        "type",
    )?;
    match t.kind(kind) {
        K::FUNCTION_TYPE => t.child(kind, "type"),
        K::TYPE_LITERAL => t
            .listed(kind, "members")
            .into_iter()
            .find(|member| t.kind(*member) == K::CALL_SIGNATURE)
            .and_then(|signature| t.child(signature, "type")),
        _ => None,
    }
}

/// The annotation the Node check finds for a parameter or a function: the written one, or in a JavaScript
/// file the one in its `@param`, `@type` or `@returns` tag.
pub fn written_type(t: T, node: u32, script: bool) -> Option<u32> {
    let documented = || {
        t.documented_child(node, "type")
            .or_else(|| return_type_of_value(t, node))
    };
    t.child(node, "type").or_else(|| script.then(documented).flatten())
}

/// That annotation, when the Node check takes it for a type.
pub fn effective_type(t: T, node: u32, script: bool) -> Option<u32> {
    written_type(t, node, script).filter(|kind| !is_made_from_tags(t, *kind))
}
