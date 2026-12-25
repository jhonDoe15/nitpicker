//! `no-per-call-debounce`: a debounced or throttled function created per call or per render, so nothing is
//! debounced. Ported from `no-per-call-debounce.mts`.
use super::calls::debounce_name;
use crate::typescript::rules::Context;
use crate::typescript::rules::runtime::lifecycles::close::function_name;
use crate::typescript::rules::runtime::lifecycles::per_item::is_one_time_name;
use crate::typescript::rules::runtime::lifecycles::scopes::{
    callee_property, enclosing_method, hook_callback_of, is_constructor_function, is_function, nearest_function,
    react_component,
};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::nodes::is_called;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-per-call-debounce";
const KEEPERS: &[&str] = &[
    "useMemo",
    "useCallback",
    "useRef",
    "useState",
    "useEffect",
    "useLayoutEffect",
    "useImperativeHandle",
];

fn returned(call: Node) -> bool {
    call.parent().is_some_and(|parent| {
        parent.is("ReturnStatement") || (parent.is("ArrowFunctionExpression") && parent.node("body") == Some(call))
    })
}

fn is_keeper(name: Option<String>) -> bool {
    name.is_some_and(|name| KEEPERS.contains(&name.as_str()))
}

fn kept_by_hook(call: Node, component: Node) -> bool {
    let Some(parent) = call.parent() else { return false };
    if parent.is("CallExpression") && is_keeper(callee_property(parent)) {
        return true;
    }
    let stored = parent.is("AssignmentExpression")
        && parent.node("right") == Some(call)
        && parent.node("left").is_some_and(|left| {
            left.is("MemberExpression") && name_of(left.node("property")).as_deref() == Some("current")
        });
    if stored {
        return true;
    }
    for ancestor in call.ancestors() {
        if ancestor == component {
            return false;
        }
        if is_function(ancestor) && is_keeper(hook_callback_of(ancestor)) {
            return true;
        }
    }
    false
}

fn per_call_in_class(call: Node) -> bool {
    let Some(method) = enclosing_method(call) else {
        return false;
    };
    let Some(name) = function_name(method) else {
        return false;
    };
    !is_constructor_function(method)
        && !is_one_time_name(&name)
        && call
            .parent()
            .is_some_and(|parent| parent.is("CallExpression") && parent.nodes("arguments").contains(&call))
}

fn declared_identifiers(pattern: Node) -> Vec<Node> {
    match pattern.kind() {
        "Identifier" => vec![pattern],
        "ObjectPattern" => pattern
            .nodes("properties")
            .into_iter()
            .flat_map(|property| {
                declared_identifiers(if property.is("Property") {
                    property.node("value").unwrap_or(property)
                } else {
                    property
                })
            })
            .collect(),
        "ArrayPattern" => pattern
            .nodes("elements")
            .into_iter()
            .flat_map(declared_identifiers)
            .collect(),
        "AssignmentPattern" => pattern.node("left").map(declared_identifiers).unwrap_or_default(),
        "RestElement" => pattern.node("argument").map(declared_identifiers).unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn invoked_locally<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> bool {
    let Some(parent) = call.parent().filter(|parent| parent.is("VariableDeclarator")) else {
        return false;
    };
    let host = nearest_function(call);
    if host.and_then(function_name).is_some_and(|name| is_one_time_name(&name)) {
        return false;
    }
    let Some(id) = parent.node("id") else { return false };
    declared_identifiers(id)
        .into_iter()
        .filter_map(|identifier| scopes.declared_named(identifier))
        .flat_map(|variable| scopes.references(variable))
        .any(|reference| {
            let user = reference.identifier.parent();
            user.is_some_and(|user| {
                user.is("CallExpression")
                    && user.node("callee") == Some(reference.identifier)
                    && nearest_function(user) == host
            })
        })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(name) = debounce_name(scopes, call) else {
            continue;
        };
        if nearest_function(call).is_none() || returned(call) {
            continue;
        }
        let per_call = is_called(call)
            || match react_component(call) {
                None => per_call_in_class(call) || invoked_locally(scopes, call),
                Some(component) => !kept_by_hook(call, component),
            };
        if per_call {
            let message = format!(
                "{name}() creates a new {name}d function with its own timer on every call or render, so nothing is {name}d and each event still fires. Create it once (a class field, module scope, `useMemo` or `useRef`) and call that function. An exception fits only when the function runs once per instance."
            );
            found.push((call.start(), call.end(), message));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
