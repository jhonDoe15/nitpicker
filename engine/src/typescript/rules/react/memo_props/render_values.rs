//! `memo-props/render-values.mts`: the functions a JSX element renders in, and which values in them are new on
//! every render.
use super::fallbacks::prop_branches;
use crate::typescript::rules::react::is_function;
use crate::typescript::rules::react::names::{function_label, is_component_name};
use crate::typescript::rules::react::stores::fresh_values::fresh_value;
use crate::typescript::rules::react::variable_scope::variable_scope_block;
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

/// `UnstableKind`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnstableKind {
    Object,
    Array,
    EmptyArray,
    Function,
    Element,
}

const TYPE_WRAPPERS: [&str; 5] = [
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
    "ChainExpression",
];

fn is_list_callback(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    if !(function.is("ArrowFunctionExpression") || function.is("FunctionExpression")) {
        return false;
    }
    let Some(callee) = call.node("callee").map(|callee| unwrap(callee, &TYPE_WRAPPERS)) else {
        return false;
    };
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return false;
    }
    let Some(method) = callee
        .node("property")
        .filter(|property| property.is("Identifier"))
        .and_then(|property| property.name())
    else {
        return false;
    };
    let arguments = call.list("arguments");
    let argument = |index: usize| arguments.get(index).copied().flatten() == Some(function);
    let array_from = method == "from"
        && callee
            .node("object")
            .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("Array"))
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
    let Some(callee) = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    let property = callee.node("property").filter(|property| property.is("Identifier"));
    !callee.flag("computed") && property.is_some_and(|property| property.name().as_deref() == Some("bind"))
}

fn written_kind(plain: Node) -> Option<UnstableKind> {
    if is_bind_call(plain) {
        return Some(UnstableKind::Function);
    }
    match plain.kind() {
        "ObjectExpression" => Some(UnstableKind::Object),
        "ArrayExpression" => Some(UnstableKind::Array),
        "CallExpression" => fresh_value(plain).map(|what| {
            if what.starts_with("the new object") {
                UnstableKind::Object
            } else {
                UnstableKind::Array
            }
        }),
        "ArrowFunctionExpression" | "FunctionExpression" | "FunctionDeclaration" => Some(UnstableKind::Function),
        "JSXElement" | "JSXFragment" => Some(UnstableKind::Element),
        _ => None,
    }
}

struct Search<'a, 's> {
    scopes: &'a Scopes<'a, 's>,
    render_functions: &'a [Node<'s>],
    seen: Vec<Node<'s>>,
}

impl<'s> Search<'_, 's> {
    fn branch_kind(&mut self, branch: Node<'s>) -> Option<UnstableKind> {
        if branch.is("Identifier") {
            self.defined_kind(branch)
        } else {
            written_kind(branch)
        }
    }

    fn value_kind(&mut self, value: Node<'s>) -> Option<UnstableKind> {
        let branches = prop_branches(self.scopes, value);
        let chosen = branches.len() > 1;
        let kinds: Vec<UnstableKind> = branches
            .into_iter()
            .filter_map(|branch| {
                let kind = self.branch_kind(branch)?;
                let empty = chosen && branch.is("ArrayExpression") && branch.list("elements").is_empty();
                Some(if empty { UnstableKind::EmptyArray } else { kind })
            })
            .collect();
        kinds
            .iter()
            .copied()
            .find(|kind| *kind != UnstableKind::EmptyArray)
            .or_else(|| kinds.first().copied())
    }

    fn defined_kind(&mut self, identifier: Node<'s>) -> Option<UnstableKind> {
        variable_of(self.scopes, identifier)?;
        let definitions = defs(self.scopes, identifier);
        let [definition] = definitions.as_slice() else {
            return None;
        };
        let owner = variable_scope_block(definition)?;
        if self.seen.contains(&definition.node) || !self.render_functions.contains(&owner) {
            return None;
        }
        self.seen.push(definition.node);
        if definition.kind == DefKind::FunctionName {
            return Some(UnstableKind::Function);
        }
        let plain_const = definition.kind == DefKind::Variable
            && definition.node.parent().and_then(|list| list.text("kind")).as_deref() == Some("const")
            && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
        self.value_kind(definition.node.node("init").filter(|_| plain_const)?)
    }
}

/// `unstableKindOf`.
pub fn unstable_kind_of<'s>(
    scopes: &Scopes<'_, 's>,
    value: Node<'s>,
    render_functions: &[Node<'s>],
) -> Option<UnstableKind> {
    Search {
        scopes,
        render_functions,
        seen: Vec::new(),
    }
    .value_kind(value)
}
