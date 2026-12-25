//! `getFunctionId`, `getFunctionComponentId` and `isFunctionComponentDefinition` of `@eslint-react/core`.
use super::super::{find_parent, parent_past_types};
use super::hint;
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::{callee_name, is_api, unwrap};
use crate::typescript::rules::support::view::Node;

const TYPE_ASSERTIONS: [&str; 4] = [
    "TSAsExpression",
    "TSTypeAssertion",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
];
const FUNCTION_EXPRESSIONS: [&str; 2] = ["ArrowFunctionExpression", "FunctionExpression"];
const SIGNIFICANT: [&str; 5] = [
    "JSXExpressionContainer",
    "ArrowFunctionExpression",
    "FunctionExpression",
    "Property",
    "ClassBody",
];

/// `RE_COMPONENT_NAME`.
pub fn is_component_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
}

/// `RE_COMPONENT_NAME_LOOSE`.
pub fn is_loose_component_name(name: &str) -> bool {
    is_component_name(name.strip_prefix('_').unwrap_or(name))
}

/// `getFunctionId`: the name a function is declared or assigned under.
pub fn function_id(node: Node) -> Option<Node> {
    if let Some(id) = node.node("id") {
        return Some(id);
    }
    let parent = node.parent()?;
    let is_value = |key: &str| parent.node(key) == Some(node);
    match parent.kind() {
        "VariableDeclarator" if is_value("init") => parent.node("id"),
        "AssignmentExpression" if is_value("right") && parent.text("operator").as_deref() == Some("=") => {
            parent.node("left")
        }
        "Property" if is_value("value") && !parent.flag("computed") => parent.node("key"),
        "PropertyDefinition" | "MethodDefinition" if is_value("value") => parent.node("key"),
        "AssignmentPattern" if is_value("right") => parent.node("left"),
        "ConditionalExpression" => function_id(parent),
        kind if TYPE_ASSERTIONS.contains(&kind) => function_id(parent),
        _ => None,
    }
}

/// `isMemoCall || isForwardRefCall`.
fn is_wrapper_call(context: &Context, node: Node) -> bool {
    node.is("CallExpression")
        && node.node("callee").is_some_and(|callee| {
            is_api(context, unwrap(callee), "memo") || is_api(context, unwrap(callee), "forwardRef")
        })
}

/// `isCreateElementCall`.
pub fn is_create_element_call(context: &Context, node: Node) -> bool {
    node.is("CallExpression")
        && node
            .node("callee")
            .is_some_and(|callee| is_api(context, unwrap(callee), "createElement"))
}

/// `getFunctionComponentId`: the function's id, else the declarator around one or two `memo`/`forwardRef` calls.
pub fn component_id<'v>(context: &Context, node: Node<'v>) -> Option<Node<'v>> {
    if let Some(id) = function_id(node) {
        return Some(id);
    }
    let parent = parent_past_types(node).filter(|parent| is_wrapper_call(context, *parent))?;
    let outer = parent.parent()?;
    if outer.is("VariableDeclarator") {
        return outer.node("id");
    }
    let declarator = outer
        .parent()
        .filter(|declarator| is_wrapper_call(context, outer) && declarator.is("VariableDeclarator"))?;
    declarator.node("id")
}

/// `isFunctionWithLooseComponentName`.
pub fn is_loose_component(context: &Context, function: Node, allow_none: bool) -> bool {
    let Some(id) = component_id(context, function) else {
        return allow_none;
    };
    let name = match id.kind() {
        "Identifier" => id.name(),
        "MemberExpression" => id
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name()),
        _ => return false,
    };
    name.is_some_and(|name| is_loose_component_name(&name))
}

/// `isClassComponent`: the class extends `Component` or `PureComponent`.
pub fn is_class_component(node: Node) -> bool {
    let Some(superclass) = node.node("superClass") else {
        return false;
    };
    let name = match superclass.kind() {
        "Identifier" => superclass.name(),
        "MemberExpression" => superclass
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name()),
        _ => None,
    };
    name.is_some_and(|name| name == "Component" || name == "PureComponent")
}

/// `isRenderMethodCallback`.
fn is_render_method_callback(node: Node) -> bool {
    let Some(member) = node
        .parent()
        .filter(|parent| parent.is("PropertyDefinition") || parent.is("MethodDefinition"))
    else {
        return false;
    };
    let Some(class) = member.parent().and_then(|body| body.parent()) else {
        return false;
    };
    let render = member
        .node("key")
        .filter(|key| key.is("Identifier"))
        .and_then(|key| key.name())
        .is_some_and(|name| name.starts_with("render"));
    render && (class.is("ClassDeclaration") || class.is("ClassExpression")) && is_class_component(class)
}

/// `isCreateElementChildrenArgument`.
fn is_create_element_child(context: &Context, node: Node) -> bool {
    let Some(call) = parent_past_types(node).filter(|parent| is_create_element_call(context, *parent)) else {
        return false;
    };
    call.nodes("arguments")
        .into_iter()
        .skip(2)
        .any(|argument| unwrap(argument) == node)
}

fn excluded_by_place(context: &Context, node: Node, parent: Node, hint: u32) -> bool {
    let callee = parent
        .node("callee")
        .filter(|_| parent.is("CallExpression"))
        .map(unwrap);
    let method = callee
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|_| callee_name(parent));
    let expression = FUNCTION_EXPRESSIONS.contains(&node.kind());
    if expression && parent.is("Property") && parent.parent().is_some_and(|object| object.is("ObjectExpression")) {
        return hint & hint::NO_OBJECT_METHOD != 0;
    }
    if expression && (parent.is("MethodDefinition") || parent.is("PropertyDefinition")) {
        return false;
    }
    if parent.is("ArrayPattern") {
        return hint & hint::NO_ARRAY_PATTERN_ELEMENT != 0;
    }
    if parent.is("ArrayExpression") {
        return hint & hint::NO_ARRAY_ELEMENT != 0;
    }
    match method.as_deref() {
        Some("map") => return hint & hint::NO_MAP_CALLBACK != 0,
        Some("flatMap") => return hint & hint::NO_FLAT_MAP_CALLBACK != 0,
        _ => {}
    }
    let arbitrary = parent.is("CallExpression")
        && function_id(node).is_none()
        && !is_wrapper_call(context, parent)
        && !is_create_element_call(context, parent);
    arbitrary && hint & hint::NO_CALL_CALLBACK != 0
}

/// `isFunctionComponentDefinition`.
pub fn is_definition(context: &Context, node: Node, hint: u32) -> bool {
    if !is_loose_component(context, node, true) {
        return false;
    }
    let Some(parent) = parent_past_types(node) else {
        return false;
    };
    if is_render_method_callback(node)
        || is_create_element_child(context, node)
        || excluded_by_place(context, node, parent, hint)
    {
        return false;
    }
    find_parent(node, |ancestor| SIGNIFICANT.contains(&ancestor.kind()))
        .is_none_or(|significant| !significant.is("JSXExpressionContainer"))
}
