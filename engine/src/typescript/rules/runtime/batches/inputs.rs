//! `batch-inputs.mts`: which expressions list independent inputs.
use crate::typescript::rules::runtime::function_values::declaration_kind;
use crate::typescript::rules::runtime::processes::resolve::wrapped_expression;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const INPUT_NAMES: &[&str] = &[
    "files",
    "paths",
    "filePaths",
    "fileNames",
    "modules",
    "projects",
    "packages",
];
const LISTING_CALLEES: &[&str] = &["readdir", "readdirSync", "glob", "globSync", "fastGlob", "globby"];
const ASSERTION_FORMS: &[&str] = &["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];
const LISTING_WRAPPERS: &[&str] = &[
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "AwaitExpression",
];

/// `unwrapOf`: under the wrappers of the given kinds.
pub fn unwrap_of<'v>(mut node: Node<'v>, kinds: &[&str]) -> Node<'v> {
    while let Some(inner) = wrapped_expression(node, kinds) {
        node = inner;
    }
    node
}

/// `calleeNameOf`: the name of an identifier callee or of the member a plain member callee calls.
pub fn callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return name_of(Some(callee));
    }
    (callee.is("MemberExpression") && !callee.flag("computed"))
        .then(|| name_of(callee.node("property")))
        .flatten()
}

fn is_listing(node: Node) -> bool {
    let inner = unwrap_of(node, LISTING_WRAPPERS);
    inner.is("CallExpression")
        && inner
            .node("callee")
            .and_then(callee_name)
            .is_some_and(|name| LISTING_CALLEES.contains(&name.as_str()))
}

fn is_named_input(node: Node) -> bool {
    if node.is("Identifier") {
        return name_of(Some(node)).is_some_and(|name| INPUT_NAMES.contains(&name.as_str()));
    }
    node.is("MemberExpression")
        && !node.flag("computed")
        && name_of(node.node("property")).is_some_and(|name| INPUT_NAMES.contains(&name.as_str()))
}

fn is_listed_variable(scopes: &Scopes, node: Node) -> bool {
    let definitions = defs(scopes, node);
    let Some(definition) = definitions.first() else {
        return false;
    };
    definition.kind == DefKind::Variable
        && declaration_kind(definition.node) == Some("const")
        && definition.node.node("init").is_some_and(is_listing)
}

/// `isIndependentInputs`.
pub fn is_independent_inputs(scopes: &Scopes, node: Node) -> bool {
    let inner = unwrap_of(node, ASSERTION_FORMS);
    is_named_input(inner) || is_listing(inner) || (inner.is("Identifier") && is_listed_variable(scopes, inner))
}
