//! `dom-quiet.mts`: a lookup of an element in the document, and a loop that leaves the page alone.
use crate::typescript::rules::repeated_runs::{member_chain, member_name, some_node};
use crate::typescript::rules::repeated_work::{first_def, is_global, plain};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const DOM_LOOKUPS: &[&str] = &[
    "getElementById",
    "getElementsByClassName",
    "getElementsByName",
    "getElementsByTagName",
    "querySelector",
    "querySelectorAll",
];
const DOM_CHANGES: &[&str] = &[
    "after",
    "append",
    "appendChild",
    "before",
    "blur",
    "checked",
    "classList",
    "className",
    "click",
    "dataset",
    "disabled",
    "focus",
    "hidden",
    "id",
    "innerHTML",
    "innerText",
    "insertAdjacentElement",
    "insertAdjacentHTML",
    "insertAdjacentText",
    "insertBefore",
    "outerHTML",
    "prepend",
    "remove",
    "removeAttribute",
    "removeChild",
    "replaceChild",
    "replaceChildren",
    "replaceWith",
    "setAttribute",
    "style",
    "textContent",
    "toggleAttribute",
    "value",
];
const DATA_TYPES: &[&str] = &["Array", "Map", "Set", "WeakMap", "WeakSet"];
const PURE_FUNCTIONS: &[&str] = &["Boolean", "Number", "String"];
const PURE_GLOBALS: &[&str] = &[
    "Array", "Boolean", "console", "JSON", "Math", "Number", "Object", "String",
];

fn named(node: Node, names: &[&str]) -> bool {
    node.is("Identifier") && names.contains(&node.name().unwrap_or_default().as_ref())
}

fn is_document(scopes: &Scopes, node: Node) -> bool {
    let value = plain(node);
    if value.is("Identifier") {
        return value.name().as_deref() == Some("document") && is_global(scopes, value);
    }
    value.is("MemberExpression")
        && !value.flag("computed")
        && value
            .node("property")
            .is_some_and(|property| named(property, &["document"]))
        && value
            .node("object")
            .is_some_and(|object| named(object, &["window", "globalThis"]))
}

/// `isDocumentLookup`: `document.querySelector(...)` and the other lookups of an element.
pub fn is_document_lookup(scopes: &Scopes, call: Node) -> bool {
    if !call.is("CallExpression") {
        return false;
    }
    let Some(callee) = call.node("callee").map(plain) else {
        return false;
    };
    callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee
            .node("property")
            .is_some_and(|property| named(property, DOM_LOOKUPS))
        && callee.node("object").is_some_and(|object| is_document(scopes, object))
}

fn root_of(node: Node) -> Node {
    *member_chain(node).last().expect("chain")
}

fn is_plain_data(declarator: Node) -> bool {
    let Some(init) = declarator
        .node("init")
        .filter(|_| declarator.is("VariableDeclarator"))
        .map(plain)
    else {
        return false;
    };
    init.is("ArrayExpression")
        || init.is("ObjectExpression")
        || (init.is("NewExpression") && init.node("callee").is_some_and(|callee| named(callee, DATA_TYPES)))
}

fn owned_root(scopes: &Scopes, root: Node) -> bool {
    if !root.is("Identifier") {
        return false;
    }
    match first_def(scopes, root) {
        None => named(root, PURE_GLOBALS),
        Some(definition) => is_plain_data(definition.node),
    }
}

fn owned_name(scopes: &Scopes, target: Node, boundary: Node) -> bool {
    target.is("Identifier")
        && variable_of(scopes, target).is_some_and(|symbol| {
            scopes
                .defs(symbol)
                .iter()
                .any(|definition| boundary.contains(definition.name))
        })
}

fn changes_page(scopes: &Scopes, node: Node, boundary: Node) -> bool {
    match node.kind() {
        "AwaitExpression" => return true,
        "NewExpression" => return false,
        "AssignmentExpression" => {
            let Some(left) = node.node("left") else { return false };
            return !owned_name(scopes, left, boundary)
                && (DOM_CHANGES.contains(&member_name(left).unwrap_or_default().as_str())
                    || !owned_root(scopes, root_of(left)));
        }
        _ => {}
    }
    if !node.is("CallExpression") || is_document_lookup(scopes, node) {
        return false;
    }
    let Some(callee) = node.node("callee").map(plain) else {
        return false;
    };
    if callee.is("Identifier") {
        return !(named(callee, PURE_FUNCTIONS) && owned_root(scopes, callee));
    }
    !callee.is("MemberExpression")
        || DOM_CHANGES.contains(&member_name(callee).unwrap_or_default().as_str())
        || callee
            .node("object")
            .is_none_or(|object| !owned_root(scopes, root_of(object)))
}

/// `leavesPageAlone`: nothing under the boundary awaits, writes outside it or calls what could change the page.
pub fn leaves_page_alone(scopes: &Scopes, boundary: Node) -> bool {
    !some_node(boundary, &mut |node| changes_page(scopes, node, boundary))
}
