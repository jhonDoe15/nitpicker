//! `react-x/no-nested-component-definitions`: a component declared inside another component, in a render method or
//! in props. The message keeps the period the preset's hint adds after the template's closing placeholder.
use super::super::render::components::{
    component_id, components, hint, is_create_element_call, is_loose_component_name,
};
use super::super::render::{find_parent, is_function, is_type_expression};
use super::super::{qualified_name, unwrap};
use super::{class_components, is_api_call};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

pub const RULE: &str = "react-x/no-nested-component-definitions";

const HINT: u32 = hint::NO_NUMBER
    | hint::NO_BOOLEAN
    | hint::NO_NULL
    | hint::NO_STRING
    | hint::NO_UNDEFINED
    | hint::BOTH_LOGICAL_SIDES
    | hint::BOTH_CONDITIONAL_BRANCHES
    | hint::NO_ARRAY_PATTERN_ELEMENT
    | hint::NO_ARRAY_ELEMENT
    | hint::NO_MAP_CALLBACK
    | hint::NO_FLAT_MAP_CALLBACK;
const WRAPPERS: [&str; 15] = [
    "connect",
    "createFragmentContainer",
    "createPaginationContainer",
    "createRefetchContainer",
    "forwardRef",
    "graphql",
    "memo",
    "observer",
    "useCallback",
    "withFormik",
    "withHandlers",
    "withLifecycle",
    "withProps",
    "withRouter",
    "withState",
];
const TOP_LEVEL: &str = "Move it to the top level.";
const OR_PROP: &str = "Move it to the top level or pass it as a prop.";

/// `getInnermostCall`.
fn innermost(call: Node) -> Node {
    let mut call = call;
    while let Some(inner) = call
        .node("callee")
        .map(unwrap)
        .filter(|callee| callee.is("CallExpression"))
    {
        call = inner;
    }
    call
}

/// `isComponentWrapperCall`.
fn is_wrapper_call(context: &Context, call: Node, argument: Node) -> bool {
    if call.node("callee").map(unwrap) == Some(argument) {
        return false;
    }
    let call = innermost(call);
    WRAPPERS.iter().any(|api| is_api_call(context, call, api))
}

fn past_types<'v>(current: &mut Node<'v>, parent: &mut Option<Node<'v>>) {
    while let Some(wrapper) = parent.filter(|parent| is_type_expression(*parent)) {
        *current = wrapper;
        *parent = wrapper.parent();
    }
}

/// `getWrapperCallBoundName`.
fn bound_name(context: &Context, function: Node) -> Option<String> {
    let mut current = function;
    let mut parent = current.parent();
    past_types(&mut current, &mut parent);
    while let Some(call) =
        parent.filter(|parent| parent.is("CallExpression") && is_wrapper_call(context, *parent, current))
    {
        current = call;
        parent = call.parent();
        past_types(&mut current, &mut parent);
    }
    let id = parent
        .filter(|parent| parent.is("VariableDeclarator"))?
        .node("id")
        .filter(|id| id.is("Identifier"))?;
    id.name().map(Cow::into_owned)
}

/// `isInsideJSXAttributeValue`.
fn in_attribute_value(node: Node) -> bool {
    node.parent().is_some_and(|parent| parent.is("JSXAttribute"))
        || find_parent(node, |ancestor| {
            ancestor.is("JSXAttribute")
                && ancestor
                    .node("value")
                    .is_some_and(|value| value.is("JSXExpressionContainer"))
        })
        .is_some()
}

/// `isInsideCreateElementProps`.
fn in_create_element_props(context: &Context, node: Node) -> bool {
    let Some(call) = find_parent(node, |ancestor| is_create_element_call(context, ancestor)) else {
        return false;
    };
    let Some(object) = find_parent(node, |ancestor| ancestor.is("ObjectExpression")) else {
        return false;
    };
    call.nodes("arguments").get(1) == Some(&object)
}

/// `isInsideRenderMethod`.
fn in_render_method(node: Node) -> bool {
    find_parent(node, |ancestor| {
        let member = ancestor.is("PropertyDefinition") || ancestor.is("MethodDefinition");
        let render = ancestor
            .node("key")
            .is_some_and(|key| key.is("Identifier") && key.name().is_some_and(|name| name.starts_with("render")));
        let class = ancestor
            .parent()
            .and_then(|body| body.parent())
            .filter(|class| class.is("ClassDeclaration") || class.is("ClassExpression"));
        member && render && class.is_some_and(super::super::render::components::is_class_component)
    })
    .is_some()
}

fn suggestion(component: Node) -> &'static str {
    if component.parent().is_some_and(|parent| parent.is("Property")) {
        OR_PROP
    } else {
        TOP_LEVEL
    }
}

pub fn check(context: &mut Context) {
    let functions = components(context, HINT);
    let classes = class_components(context);
    let enclosed = |node: Node| {
        find_parent(node, |ancestor| {
            if is_function(ancestor) {
                return functions.contains(&ancestor);
            }
            (ancestor.is("ClassDeclaration") || ancestor.is("ClassExpression")) && classes.contains(&ancestor)
        })
        .is_some()
    };
    let mut found: Vec<(Node, &str)> = Vec::new();
    for component in &functions {
        let name = component_id(context, *component)
            .map(|id| qualified_name(context, id))
            .or_else(|| bound_name(context, *component));
        if !name.is_some_and(|name| is_loose_component_name(&name)) {
            continue;
        }
        if in_attribute_value(*component) || in_create_element_props(context, *component) {
            found.push((*component, OR_PROP));
        } else if enclosed(*component) {
            found.push((*component, suggestion(*component)));
        } else if in_render_method(*component) {
            found.push((*component, TOP_LEVEL));
        }
    }
    for class in &classes {
        if enclosed(*class) {
            found.push((*class, suggestion(*class)));
        }
    }
    for (node, advice) in found {
        let message = format!("Do not nest component definitions inside other components or props. {advice}.");
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
