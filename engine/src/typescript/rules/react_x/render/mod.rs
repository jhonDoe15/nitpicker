//! The render rules of `eslint-plugin-react-x`: `immutability`, `purity`, `refs`, `set-state-in-render` and
//! `static-components`, on the components and hooks `@eslint-react/core` finds, with the `@eslint-react/ast` helpers
//! they read the tree through.
pub(crate) mod components;
mod immutability;
mod per_render;
mod purity;
mod refs;

use super::unwrap;
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::variable_of;
pub use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;

pub const IMMUTABILITY: &str = immutability::RULE;
pub const PURITY: &str = purity::RULE;
pub const REFS: &str = refs::RULE;
pub const SET_STATE: &str = per_render::SET_STATE;
pub const STATIC_COMPONENTS: &str = per_render::STATIC_COMPONENTS;

pub const CHECKS: [(&str, fn(&mut Context)); 5] = [
    (IMMUTABILITY, immutability::check),
    (PURITY, purity::check),
    (REFS, refs::check),
    (SET_STATE, per_render::set_state),
    (STATIC_COMPONENTS, per_render::static_components),
];

const TYPE_EXPRESSIONS: [&str; 5] = [
    "TSAsExpression",
    "TSTypeAssertion",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "TSInstantiationExpression",
];

/// `Check.isTypeExpression`.
pub fn is_type_expression(node: Node) -> bool {
    TYPE_EXPRESSIONS.contains(&node.kind())
}

/// `Check.isIdentifier(node, name)`.
pub fn is_identifier(node: Node, name: Option<&str>) -> bool {
    node.is("Identifier") && name.is_none_or(|name| node.name().as_deref() == Some(name))
}

/// `isRefLikeName`.
pub fn is_ref_name(name: &str) -> bool {
    name == "ref" || name.ends_with("Ref")
}

/// `Traverse.findParent(node, test)`: the closest strict ancestor that passes, not past the program.
pub fn find_parent<'v>(node: Node<'v>, test: impl Fn(Node<'v>) -> bool) -> Option<Node<'v>> {
    node.ancestors().find(|ancestor| test(*ancestor))
}

/// `Traverse.findParent(node, Check.isFunction)`.
pub fn enclosing_function(node: Node) -> Option<Node> {
    find_parent(node, is_function)
}

/// The parent, past the type expressions around the node.
pub fn parent_past_types(node: Node) -> Option<Node> {
    let mut parent = node.parent();
    while let Some(wrapper) = parent.filter(|parent| is_type_expression(*parent)) {
        parent = wrapper.parent();
    }
    parent
}

/// `Extract.getMemberChain`: the base, then each property in access order.
pub fn member_chain(node: Node) -> Vec<Node> {
    let mut members = Vec::new();
    let mut current = unwrap(node);
    while current.is("MemberExpression") {
        if let Some(property) = current.node("property") {
            members.push(unwrap(property));
        }
        match current.node("object") {
            Some(object) => current = unwrap(object),
            None => break,
        }
    }
    members.push(current);
    members.reverse();
    members
}

/// `Extract.getAssignmentTargets`: the identifiers and members a write target or pattern writes.
pub fn assignment_targets(node: Node) -> Vec<Node> {
    let target = unwrap(node);
    match target.kind() {
        "Identifier" | "MemberExpression" => vec![target],
        "ArrayPattern" => target
            .list("elements")
            .into_iter()
            .flatten()
            .flat_map(assignment_targets)
            .collect(),
        "AssignmentPattern" => target.node("left").map(assignment_targets).unwrap_or_default(),
        "ObjectPattern" => target
            .nodes("properties")
            .into_iter()
            .flat_map(|property| {
                let key = if property.is("RestElement") {
                    "argument"
                } else {
                    "value"
                };
                property.node(key).map(assignment_targets).unwrap_or_default()
            })
            .collect(),
        "RestElement" => target.node("argument").map(assignment_targets).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// `Extract.getPropertyName(property, "max")`.
pub fn property_name(property: Node) -> Option<String> {
    let key = unwrap(property.node("key")?);
    if key.is("Identifier") && !property.flag("computed") {
        return key.name().map(|name| name.into_owned());
    }
    if key.is("Literal") && matches!(key.get("value"), Value::Text(..)) {
        return key.text("value").map(|value| value.into_owned());
    }
    if key.is("TemplateLiteral") && key.nodes("expressions").is_empty() {
        let quasi = key.nodes("quasis").into_iter().next()?;
        let Value::Node(index) = quasi.get("value") else {
            return None;
        };
        let value = quasi.view.at(index);
        return value
            .text("cooked")
            .or_else(|| value.text("raw"))
            .map(|text| text.into_owned());
    }
    None
}

/// `sourceCode.getText(node)`.
pub fn text_of(context: &Context, node: Node) -> String {
    context.file.slice(node.start(), node.end()).to_string()
}

/// `findVariable(getScope(node), node)`.
pub fn variable(scopes: &Scopes, identifier: Node) -> Option<SymbolId> {
    variable_of(scopes, identifier)
}

/// `variable.defs`, in ESLint's order.
pub fn defs_of<'s>(scopes: &Scopes<'_, 's>, symbol: SymbolId) -> Vec<Def<'s>> {
    let mut found = scopes.defs(symbol);
    found.sort_by_key(|definition| (definition.kind != DefKind::Parameter, definition.name.start()));
    found
}
