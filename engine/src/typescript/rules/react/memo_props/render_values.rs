//! `memo-props/render-values.mts`: the functions a JSX element renders in, and which values in them are new on
//! every render.
use crate::typescript::rules::react::names::{function_label, is_component_name};
use crate::typescript::rules::react::variable_scope::variable_scope_block;
use crate::typescript::rules::react::is_function;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::support::nodes::unwrap;

/// `UnstableKind`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnstableKind {
    Object,
    Array,
    Function,
    Element,
}

const TYPE_WRAPPERS: [&str; 5] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression", "TSTypeAssertion", "ChainExpression"];

fn is_list_callback(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else { return false };
    if !(function.is("ArrowFunctionExpression") || function.is("FunctionExpression")) {
        return false;
    }
    let Some(callee) = call.node("callee").map(|callee| unwrap(callee, &TYPE_WRAPPERS)) else { return false };
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return false;
    }
    let Some(method) = callee.node("property").filter(|property| property.is("Identifier")).and_then(|property| property.name()) else {
        return false;
    };
    let arguments = call.list("arguments");
    let argument = |index: usize| arguments.get(index).copied().flatten() == Some(function);
    let array_from = method == "from"
        && callee.node("object").is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("Array"))
        && argument(1);
    array_from || ((method == "map" || method == "flatMap") && argument(0))
}

/// `renderFunctionsOf`: the functions around the node up to the component, or nothing when it is not in one.
pub fn render_functions_of(node: Node) -> Vec<Node> {
    let mut chain = Vec::new();
    for function in node.ancestors().filter(|ancestor| is_function(*ancestor)) {
        chain.push(function);
        if !is_list_callback(function) {
            let label = function_label(function);
            let component = is_component_name(label.as_deref()) && !function.flag("async");
            return if component { chain } else { Vec::new() };
        }
    }
    Vec::new()
}

fn is_bind_call(node: Node) -> bool {
    let Some(callee) = node.node("callee").filter(|callee| node.is("CallExpression") && callee.is("MemberExpression")) else {
        return false;
    };
    let property = callee.node("property").filter(|property| property.is("Identifier"));
    !callee.flag("computed") && property.is_some_and(|property| property.name().as_deref() == Some("bind"))
}

fn written_kind(node: Node) -> Option<UnstableKind> {
    let plain = unwrap(node, &TYPE_WRAPPERS);
    if is_bind_call(plain) {
        return Some(UnstableKind::Function);
    }
    match plain.kind() {
        "ObjectExpression" => Some(UnstableKind::Object),
        "ArrayExpression" => Some(UnstableKind::Array),
        "ArrowFunctionExpression" | "FunctionExpression" | "FunctionDeclaration" => Some(UnstableKind::Function),
        "JSXElement" | "JSXFragment" => Some(UnstableKind::Element),
        _ => None,
    }
}

fn defined_kind(scopes: &Scopes, identifier: Node, render_functions: &[Node]) -> Option<UnstableKind> {
    let definitions = defs(scopes, identifier);
    let [definition] = definitions.as_slice() else { return None };
    let owner = variable_scope_block(definition)?;
    if !render_functions.contains(&owner) {
        return None;
    }
    if definition.kind == DefKind::FunctionName {
        return Some(UnstableKind::Function);
    }
    let plain_const = definition.kind == DefKind::Variable
        && definition.node.parent().and_then(|list| list.text("kind")).as_deref() == Some("const")
        && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    written_kind(definition.node.node("init").filter(|_| plain_const)?)
}

/// `unstableKindOf`.
pub fn unstable_kind_of(scopes: &Scopes, value: Node, render_functions: &[Node]) -> Option<UnstableKind> {
    let plain = unwrap(value, &TYPE_WRAPPERS);
    if !plain.is("Identifier") {
        return written_kind(plain);
    }
    crate::typescript::rules::security_values::variable_of(scopes, plain)?;
    defined_kind(scopes, plain, render_functions)
}

