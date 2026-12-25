//! Types a JavaScript file declares in documentation comments. The Node check reads a parameter's type from
//! `@param` or `@type` and a function's return type from `@returns`; TypeScript 7 puts the same types in the
//! tree as reparsed nodes. A file is checked on the engine only when every reparsed node is one of those, in
//! a syntax both compilers read alike.
use super::syntax::T;
use crate::typescript::types::nodes::{NODE_LIST, ROOT};
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};

/// Names the JavaScript compiler gives a meaning of its own in a documentation type (`Object` is `any`,
/// `String` is `string`, `function` is `Function`, ...), which TypeScript 7 reads as plain references.
const RENAMED: &[&str] = &[
    "Object",
    "String",
    "Number",
    "BigInt",
    "Boolean",
    "Void",
    "Undefined",
    "Null",
    "Function",
    "function",
    "array",
    "promise",
];

/// The types written in documentation tags, by tag kind and place: each type node with the node its comment
/// belongs to.
type Written = HashMap<(u32, u32, u32), Vec<(u32, u32)>>;

fn is_function_like(kind: u32) -> bool {
    matches!(
        kind,
        K::FUNCTION_DECLARATION | K::FUNCTION_EXPRESSION | K::ARROW_FUNCTION | K::METHOD_DECLARATION | K::GET_ACCESSOR
    )
}

fn unparenthesized(t: T, mut node: u32) -> u32 {
    while matches!(t.kind(node), K::PARENTHESIZED_TYPE | K::PARENTHESIZED_EXPRESSION) {
        let Some(inner) = t.children(node).next() else {
            return node;
        };
        node = inner;
    }
    node
}

/// Whether a comment on this node may stand for more than one declaration, as above `const a = 1, b = 2`: the
/// Node check reads its tags for every declarator, TypeScript 7 only for the first.
fn is_shared(t: T, host: u32) -> bool {
    t.kind(host) == K::VARIABLE_STATEMENT
        && t.child(host, "declarationList")
            .is_some_and(|list| t.listed(list, "declarations").len() > 1)
}

/// The types written in `@param`, `@returns` and `@type` tags; `None` when a comment holding one is shared.
fn written_types(t: T) -> Option<Written> {
    let mut written = Written::new();
    for tag in ROOT..t.count() {
        if !matches!(
            t.kind(tag),
            K::JS_DOC_PARAMETER_TAG | K::JS_DOC_RETURN_TAG | K::JS_DOC_TYPE_TAG
        ) {
            continue;
        }
        let host = t.parent(tag).and_then(|comment| t.parent(comment)).unwrap_or(ROOT);
        let expression = t
            .children(tag)
            .find(|child| t.kind(*child) == K::JS_DOC_TYPE_EXPRESSION);
        if let Some(kind) = expression.and_then(|expression| t.children(expression).next()) {
            if is_shared(t, host) {
                return None;
            }
            written
                .entry((t.kind(tag), t.pos(kind), t.end(kind)))
                .or_default()
                .push((kind, host));
        }
    }
    Some(written)
}

fn reads_alike(t: T, node: u32) -> bool {
    let kind = t.kind(node);
    if (K::FIRST_JS_DOC_NODE..=K::LAST_JS_DOC_NODE).contains(&kind) || kind == K::OBJECT_KEYWORD {
        return false;
    }
    if kind == K::TYPE_REFERENCE {
        let renamed = t
            .child(node, "typeName")
            .filter(|name| t.kind(*name) == K::IDENTIFIER)
            .and_then(|name| t.text(name))
            .is_some_and(|name| RENAMED.contains(&&*name));
        if renamed {
            return false;
        }
    }
    t.children(node).all(|child| reads_alike(t, child))
}

/// The node and the nodes below it, by kind and place; `None` when the compiler made up any node below it.
fn shape(t: T, node: u32) -> Option<Vec<(u32, u32, u32)>> {
    let below =
        |index: &u32| std::iter::successors(t.parent(*index), |above| t.parent(*above)).any(|above| above == node);
    std::iter::once(node)
        .chain((node + 1..t.count()).take_while(below))
        .filter(|index| t.kind(*index) != NODE_LIST)
        .map(|index| (index == node || !t.is_reparsed(index)).then(|| (t.kind(index), t.pos(index), t.end(index))))
        .collect()
}

/// The type written in such a tag that the reparsed node is a faithful copy of.
fn written_in(written: &Written, t: T, node: u32, tag: u32, host: Option<u32>) -> Option<u32> {
    let copied = shape(t, node)?;
    let candidates = written.get(&(tag, t.pos(node), t.end(node)))?;
    candidates
        .iter()
        .find(|(kind, at)| host.is_none_or(|host| host == *at) && shape(t, *kind).as_ref() == Some(&copied))
        .map(|(kind, _)| *kind)
}

fn plain_value(t: T, declaration: u32) -> bool {
    t.child(declaration, "initializer").is_none_or(|value| {
        !matches!(
            t.kind(unparenthesized(t, value)),
            K::FUNCTION_EXPRESSION | K::ARROW_FUNCTION | K::CLASS_EXPRESSION
        )
    })
}

/// The written type the Node check reads where the engine reads this reparsed node, when they read it alike.
fn read_alike_from(t: T, written: &Written, node: u32) -> Option<u32> {
    let owner = t.parent(node)?;
    if t.documented_child(owner, "type") != Some(node) || !reads_alike(t, node) {
        return None;
    }
    match t.kind(owner) {
        K::PARAMETER => written_in(written, t, node, K::JS_DOC_PARAMETER_TAG, None)
            .or_else(|| written_in(written, t, node, K::JS_DOC_TYPE_TAG, Some(owner))),
        kind if is_function_like(kind) => written_in(written, t, node, K::JS_DOC_RETURN_TAG, None),
        K::VARIABLE_DECLARATION | K::PROPERTY_DECLARATION => {
            let host = if t.kind(owner) == K::VARIABLE_DECLARATION {
                t.parent(owner).and_then(|list| t.parent(list))
            } else {
                Some(owner)
            };
            let function = matches!(t.kind(unparenthesized(t, node)), K::FUNCTION_TYPE | K::CONSTRUCTOR_TYPE);
            let host = host.filter(|_| !function && plain_value(t, owner))?;
            written_in(written, t, node, K::JS_DOC_TYPE_TAG, Some(host))
        }
        _ => None,
    }
}

/// Whether the two compilers read every type the file declares in documentation comments alike: each reparsed
/// node copies a written type the Node check reads at the same place, and each written type has such a copy
/// (TypeScript 7 skips some tags the Node check reads, such as one above a second declarator).
pub fn reads_documented_types_alike(t: T) -> bool {
    let Some(written) = written_types(t) else { return false };
    let mut read = HashSet::new();
    for node in ROOT + 1..t.count() {
        if t.is_reparsed(node) && t.parent(node).is_none_or(|owner| !t.is_reparsed(owner)) {
            match read_alike_from(t, &written, node) {
                Some(source) => read.insert(source),
                None => return false,
            };
        }
    }
    written.values().flatten().all(|(kind, _)| read.contains(kind))
}

pub fn is_script(path: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|extension| path.ends_with(extension))
}

/// The type the Node check reads for a parameter or a function: the written annotation, or in a JavaScript
/// file the type of its `@param`, `@type` or `@returns` tag.
pub fn effective_type(t: T, node: u32, script: bool) -> Option<u32> {
    t.child(node, "type")
        .or_else(|| t.documented_child(node, "type").filter(|_| script))
}
