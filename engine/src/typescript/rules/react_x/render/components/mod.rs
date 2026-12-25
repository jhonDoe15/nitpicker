//! The function component and hook collectors of `@eslint-react/core`: which functions of the file are components
//! and which are hooks, as the rules see them once the whole file is walked.
mod definition;
mod jsx_like;

pub use definition::{
    component_id, function_id, is_class_component, is_component_name, is_create_element_call, is_loose_component_name,
};
use definition::{is_definition, is_loose_component};
use jsx_like::is_jsx_like;

use super::{enclosing_function, is_function};
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::{callee_name, unwrap};
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

/// `JsxDetectionHint` and `FunctionComponentDetectionHint` bits.
pub mod hint {
    pub const NO_NULL: u32 = 1 << 0;
    pub const NO_NUMBER: u32 = 1 << 1;
    pub const NO_BIGINT: u32 = 1 << 2;
    pub const NO_STRING: u32 = 1 << 3;
    pub const NO_BOOLEAN: u32 = 1 << 4;
    pub const NO_UNDEFINED: u32 = 1 << 5;
    pub const NO_EMPTY_ARRAY: u32 = 1 << 6;
    pub const ALL_ARRAY_ELEMENTS: u32 = 1 << 8;
    pub const BOTH_LOGICAL_SIDES: u32 = 1 << 9;
    pub const BOTH_CONDITIONAL_BRANCHES: u32 = 1 << 10;
    pub const NO_OBJECT_METHOD: u32 = 1 << 13;
    pub const NO_ARRAY_ELEMENT: u32 = 1 << 14;
    pub const NO_ARRAY_PATTERN_ELEMENT: u32 = 1 << 15;
    pub const NO_FLAT_MAP_CALLBACK: u32 = 1 << 16;
    pub const NO_MAP_CALLBACK: u32 = 1 << 17;
    pub const NO_CALL_CALLBACK: u32 = 1 << 18;

    /// `DEFAULT_COMPONENT_DETECTION_HINT`.
    pub const DEFAULT: u32 = NO_BIGINT
        | NO_BOOLEAN
        | NO_NUMBER
        | NO_STRING
        | NO_UNDEFINED
        | NO_CALL_CALLBACK
        | NO_ARRAY_ELEMENT
        | NO_FLAT_MAP_CALLBACK
        | NO_MAP_CALLBACK
        | NO_ARRAY_PATTERN_ELEMENT
        | ALL_ARRAY_ELEMENTS
        | BOTH_CONDITIONAL_BRANCHES
        | BOTH_LOGICAL_SIDES;
}

/// `isHookName`.
pub fn is_hook_name(name: &str) -> bool {
    name == "use"
        || name
            .strip_prefix("use")
            .and_then(|rest| rest.chars().next())
            .is_some_and(|next| next.is_ascii_uppercase() || next.is_ascii_digit())
}

/// `isHookId`: an identifier, or a member whose property has a name, named as a hook.
pub fn is_hook_id(id: Node) -> bool {
    match id.kind() {
        "Identifier" => id.name().is_some_and(|name| is_hook_name(&name)),
        "MemberExpression" => id
            .node("property")
            .and_then(|property| property.name())
            .is_some_and(|name| is_hook_name(&name)),
        _ => false,
    }
}

/// `isHookCall`.
pub fn is_hook_call(node: Node) -> bool {
    node.is("CallExpression") && callee_name(node).is_some_and(|name| is_hook_name(&name))
}

fn is_hook_tag(node: Node) -> bool {
    node.is("TaggedTemplateExpression") && node.node("tag").is_some_and(|tag| is_hook_id(unwrap(tag)))
}

/// `entry.rets`: what the function's own returns give back, and an arrow's expression body.
pub fn rets(function: Node) -> Vec<Node> {
    if let Some(body) = function
        .node("body")
        .filter(|body| function.is("ArrowFunctionExpression") && !body.is("BlockStatement"))
    {
        return vec![body];
    }
    function
        .subtree()
        .filter(|node| node.is("ReturnStatement") && enclosing_function(*node) == Some(function))
        .filter_map(|node| node.node("argument"))
        .collect()
}

fn has_memo_directive(function: Node) -> bool {
    let Some(body) = function.node("body").filter(|body| body.is("BlockStatement")) else {
        return false;
    };
    body.nodes("body").into_iter().any(|statement| {
        statement.is("ExpressionStatement")
            && matches!(statement.text("directive").as_deref(), Some("use memo" | "use no memo"))
    })
}

/// What happens directly in each function: hook calls and hook tags, and the returns.
#[derive(Default)]
struct Inside<'v> {
    hook_calls: bool,
    returns: Vec<Option<Node<'v>>>,
}

fn inside<'v>(context: &Context<'_, 'v>) -> HashMap<u32, Inside<'v>> {
    let mut found: HashMap<u32, Inside> = HashMap::new();
    let Some((view, _)) = context.estree else { return found };
    for node in view.nodes() {
        let hook = is_hook_call(node) || is_hook_tag(node);
        if !hook && !node.is("ReturnStatement") {
            continue;
        }
        let Some(function) = enclosing_function(node) else {
            continue;
        };
        let entry = found.entry(function.index).or_default();
        if hook {
            entry.hook_calls = true;
        } else {
            entry.returns.push(node.node("argument"));
        }
    }
    found
}

/// `getFunctionComponentCollector(context, { hint }).api.getAllComponents()`, in source order.
pub fn components<'v>(context: &Context<'_, 'v>, hint: u32) -> Vec<Node<'v>> {
    let Some((view, _)) = context.estree else {
        return Vec::new();
    };
    let inside = inside(context);
    let mut found = Vec::new();
    for function in view.nodes().filter(|node| is_function(*node)) {
        if !is_definition(context, function, hint) {
            continue;
        }
        let directed = has_memo_directive(function) && is_loose_component(context, function, false);
        let expression = function
            .node("body")
            .filter(|body| function.is("ArrowFunctionExpression") && !body.is("BlockStatement"));
        let own = inside.get(&function.index);
        let component = directed
            || expression.is_some_and(|body| is_jsx_like(context, Some(body), hint))
            || own.is_some_and(|own| {
                own.hook_calls || own.returns.iter().any(|argument| is_jsx_like(context, *argument, hint))
            });
        if component {
            found.push(function);
        }
    }
    found
}

/// `getHookCollector(context).api.getAllHooks()`, in source order.
pub fn hooks<'v>(context: &Context<'_, 'v>) -> Vec<Node<'v>> {
    let Some((view, _)) = context.estree else {
        return Vec::new();
    };
    view.nodes()
        .filter(|node| is_function(*node) && function_id(*node).is_some_and(is_hook_id))
        .collect()
}

/// `isComponentOrHookLikeFunction` of `set-state-in-render`.
pub fn is_component_or_hook_like(function: Node) -> bool {
    let Some(id) = function_id(function) else { return false };
    let name = match id.kind() {
        "Identifier" => id.name(),
        "MemberExpression" => id
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name()),
        _ => None,
    };
    name.is_some_and(|name| is_component_name(&name) || is_hook_name(&name))
}
