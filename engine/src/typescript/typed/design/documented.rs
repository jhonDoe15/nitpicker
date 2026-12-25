//! Types a JavaScript file declares in documentation comments. The Node check reads a parameter's type from
//! `@param` or `@type` and a function's return type from `@returns`; TypeScript 7 puts the same types in the
//! tree as reparsed nodes. Both compilers read nearly every comment alike. A file is left to the Node check
//! only when it has one of the few forms they read differently, which this module names.
use super::syntax::T;
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::kind as K;

/// Places of a `@type` tag that give both compilers the same types. Above a function declaration, for one,
/// the JavaScript compiler takes the function's signature from the tag and TypeScript 7 does not.
const TYPED_PLACES: &[u32] = &[
    K::VARIABLE_STATEMENT,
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
    t.kind(host) == K::VARIABLE_STATEMENT && t.child(host, "declarationList").is_some_and(|list| t.listed(list, "declarations").len() > 1)
}

/// Whether the tag's place gives its type to the same nodes in both compilers. A comment above
/// `const a = 1, b = 2` stands for every declarator in the Node check, and only for the first in TypeScript 7.
fn is_placed_alike(t: T, tag: u32) -> bool {
    let host = t.parent(tag).and_then(|comment| t.parent(comment)).unwrap_or(ROOT);
    match t.kind(tag) {
        K::JS_DOC_TYPE_TAG => TYPED_PLACES.contains(&t.kind(host)) && !is_shared(t, host),
        K::JS_DOC_PARAMETER_TAG | K::JS_DOC_RETURN_TAG => !is_shared(t, host),
        _ => true,
    }
}

/// Whether the braces hold nothing but the type: the compilers recover differently from text such as
/// `{Cart @x}` or `{string==}`.
fn is_whole(t: T, expression: u32) -> bool {
    let Some(kind) = t.children(expression).next() else { return true };
    let rest = t.source().slice(t.end(kind), t.end(expression));
    rest.chars().filter(|part| !part.is_whitespace() && *part != '*').eq(['}']) || !t.node_text(expression).starts_with('{')
}

/// `function(string): number` and `Object<string, number>` are types of their own in the JavaScript
/// compiler, which also reads `NaN` as a number. TypeScript 7 takes all three for names.
fn is_renamed(t: T, reference: u32) -> bool {
    let name = t.child(reference, "typeName").filter(|name| t.kind(*name) == K::IDENTIFIER).and_then(|name| t.text(name));
    match name.as_deref() {
        Some("function") => t.source().slice(t.end(reference), t.end(ROOT)).trim_start().starts_with('('),
        Some("Object") => t.has_list(reference, "typeArguments"),
        Some("NaN") => true,
        _ => false,
    }
}

fn reads_alike(t: T, node: u32, implicit_any: bool) -> bool {
    let alike = match t.kind(node) {
        K::JS_DOC_TYPE_EXPRESSION => is_whole(t, node),
        K::JS_DOC_VARIADIC_TYPE => false,
        K::OBJECT_KEYWORD => !implicit_any,
        K::TYPE_OPERATOR => !t.node_text(node).starts_with("unique"),
        K::TYPE_REFERENCE => !is_renamed(t, node),
        _ => true,
    };
    alike && t.children(node).all(|child| reads_alike(t, child, implicit_any))
}

/// `@param {() => void} [options.close]`, an optional function in the options of a parameter that has a
/// default value: the JavaScript compiler puts the function type in parentheses, which shows in the facts.
fn has_optional_function(t: T, parameter: u32) -> bool {
    let made = t.documented_child(parameter, "type").filter(|kind| is_made_from_tags(t, *kind) && (t.child(parameter, "initializer").is_some() || is_argument(t, parameter)));
    let Some(made) = made else { return false };
    let inside = |node: &u32| std::iter::successors(Some(*node), |above| t.parent(*above)).any(|above| above == made);
    (made..t.count()).take_while(inside).filter(|node| t.kind(*node) == K::PROPERTY_SIGNATURE && t.documented_child(*node, "postfixToken").is_some()).any(|property| {
        t.documented_child(property, "type").is_some_and(|kind| is_function_type(t, kind))
    })
}

fn is_function_type(t: T, kind: u32) -> bool {
    match t.kind(kind) {
        K::FUNCTION_TYPE | K::CONSTRUCTOR_TYPE => true,
        K::PARENTHESIZED_TYPE => t.children(kind).any(|inner| is_function_type(t, inner)),
        K::TYPE_LITERAL => t.listed(kind, "members").into_iter().any(|member| t.kind(member) == K::CALL_SIGNATURE),
        _ => false,
    }
}

fn is_argument(t: T, parameter: u32) -> bool {
    t.parent(parameter).and_then(|function| t.parent(function)).is_some_and(|parent| t.kind(parent) == K::CALL_EXPRESSION)
}

/// Whether the two compilers read every type the file declares in documentation comments alike. Where
/// implicit `any` is allowed, the JavaScript compiler reads a documented `object` as `any`.
pub fn reads_documented_types_alike(t: T, implicit_any: bool) -> bool {
    (ROOT..t.count()).all(|node| match t.kind(node) {
        K::JS_DOC_TYPE_EXPRESSION => t.parent(node).is_none_or(|tag| is_placed_alike(t, tag)) && reads_alike(t, node, implicit_any),
        K::PARAMETER => !has_optional_function(t, node),
        _ => true,
    })
}

pub fn is_script(path: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"].iter().any(|extension| path.ends_with(extension))
}

/// Whether TypeScript 7 made the type from a list of tags such as `@param {string} options.name`. The Node
/// check knows no type for such a parameter.
fn is_made_from_tags(t: T, kind: u32) -> bool {
    t.node_text(kind).starts_with('@')
}

/// The return type inside the function type documented for the variable or default export a function is
/// the value of, as in `/** @type {(cart: Cart) => string} */ const label = (cart) => cart.name`.
fn return_type_of_value(t: T, function: u32) -> Option<u32> {
    let holder = Some(function).filter(|_| matches!(t.kind(function), K::ARROW_FUNCTION | K::FUNCTION_EXPRESSION)).and_then(|function| t.parent(function));
    let kind = t.documented_child(holder.filter(|holder| matches!(t.kind(*holder), K::VARIABLE_DECLARATION | K::EXPORT_ASSIGNMENT))?, "type")?;
    match t.kind(kind) {
        K::FUNCTION_TYPE => t.child(kind, "type"),
        K::TYPE_LITERAL => t.listed(kind, "members").into_iter().find(|member| t.kind(*member) == K::CALL_SIGNATURE).and_then(|signature| t.child(signature, "type")),
        _ => None,
    }
}

/// The annotation the Node check finds for a parameter or a function: the written one, or in a JavaScript
/// file the one in its `@param`, `@type` or `@returns` tag.
pub fn written_type(t: T, node: u32, script: bool) -> Option<u32> {
    let documented = || t.documented_child(node, "type").or_else(|| return_type_of_value(t, node));
    t.child(node, "type").or_else(|| script.then(documented).flatten())
}

/// That annotation, when the Node check takes it for a type.
pub fn effective_type(t: T, node: u32, script: bool) -> Option<u32> {
    written_type(t, node, script).filter(|kind| !is_made_from_tags(t, *kind))
}
