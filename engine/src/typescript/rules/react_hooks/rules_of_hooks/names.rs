//! The naming helpers of `RulesOfHooks.ts`: what counts as a hook, a component, and the name of a function.
use crate::typescript::rules::support::view::Node;

pub fn is_hook_name(name: &str) -> bool {
    name == "use"
        || name
            .strip_prefix("use")
            .and_then(|rest| rest.chars().next())
            .is_some_and(|first| first.is_ascii_uppercase() || first.is_ascii_digit())
}

fn starts_upper(name: &str) -> bool {
    name.chars().next().is_some_and(|first| first.is_ascii_uppercase())
}

/// `isHook`: a hook name, or a hook read off a PascalCase namespace.
pub fn is_hook(node: Node) -> bool {
    if node.is("Identifier") {
        return node.name().is_some_and(|name| is_hook_name(&name));
    }
    if !node.is("MemberExpression") || node.flag("computed") || !node.node("property").is_some_and(is_hook) {
        return false;
    }
    node.node("object")
        .is_some_and(|object| object.is("Identifier") && object.name().is_some_and(|name| starts_upper(&name)))
}

pub fn is_component_name(node: Node) -> bool {
    node.is("Identifier") && node.name().is_some_and(|name| starts_upper(&name))
}

/// `isReactFunction`: the node's own `name`, or `React.<name>`.
pub fn is_react_function(node: Node, function: &str) -> bool {
    if node.name().as_deref() == Some(function) {
        return true;
    }
    let named = |key: &str, wanted: &str| node.node(key).and_then(|part| part.name()).as_deref() == Some(wanted);
    node.is("MemberExpression") && named("object", "React") && named("property", function)
}

fn called_by(node: Node, function: &str) -> bool {
    let callee = node
        .parent()
        .filter(|parent| parent.is("CallExpression") || parent.is("NewExpression"))
        .and_then(|parent| parent.node("callee"));
    callee.is_some_and(|callee| is_react_function(callee, function))
}

pub fn is_forward_ref_callback(node: Node) -> bool {
    called_by(node, "forwardRef")
}

pub fn is_memo_callback(node: Node) -> bool {
    called_by(node, "memo")
}

/// `getFunctionName`.
pub fn function_name(node: Node) -> Option<Node> {
    match node.kind() {
        "FunctionDeclaration" => node.node("id"),
        "FunctionExpression" if node.node("id").is_some() => node.node("id"),
        "FunctionExpression" | "ArrowFunctionExpression" => {
            let parent = node.parent()?;
            let holds = |key: &str| parent.node(key) == Some(node);
            match parent.kind() {
                "VariableDeclarator" if holds("init") => parent.node("id"),
                "AssignmentExpression" if holds("right") && parent.text("operator").as_deref() == Some("=") => {
                    parent.node("left")
                }
                "Property" if holds("value") && !parent.flag("computed") => parent.node("key"),
                "AssignmentPattern" if holds("right") && !parent.flag("computed") => parent.node("left"),
                _ => None,
            }
        }
        _ => None,
    }
}

/// `isInsideComponentOrHook`: the node or one around it is a component, a hook, or a `forwardRef` or `memo` callback.
pub fn is_inside_component_or_hook(node: Node) -> bool {
    std::iter::once(node).chain(node.ancestors()).any(|each| {
        function_name(each).is_some_and(|name| is_component_name(name) || is_hook(name))
            || is_forward_ref_callback(each)
            || is_memo_callback(each)
    })
}

pub fn is_inside(node: Node, kinds: &[&str]) -> bool {
    std::iter::once(node)
        .chain(node.ancestors())
        .any(|each| kinds.contains(&each.kind()))
}

/// `getNodeWithoutReactNamespace`.
pub fn without_react_namespace(node: Node) -> Node {
    let plain = node.is("MemberExpression")
        && !node.flag("computed")
        && node
            .node("object")
            .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("React"))
        && node.node("property").is_some_and(|property| property.is("Identifier"));
    if plain {
        node.node("property").unwrap_or(node)
    } else {
        node
    }
}

pub fn is_use_effect_event(node: Node) -> bool {
    node.is("Identifier") && node.name().as_deref() == Some("useEffectEvent")
}
