//! Component and hook names, as `support/component-names.mts` reads them off a function.
use super::{is_function, name_of};
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const COMPONENT_WRAPPERS: [&str; 3] = ["memo", "forwardRef", "observer"];
const NULLISH_WRAPPERS: [&str; 3] = ["ChainExpression", "TSNonNullExpression", "TSAsExpression"];

static HOOK_LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^use[A-Z0-9]").expect("pattern"));
static SERVER_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[/.-])server(?:[/.-]|$)").expect("pattern"));

/// `unwrapped` of syntax-views: under optional chains, `!` and `as`.
pub fn unwrapped(node: Node) -> Node {
    unwrap(node, &NULLISH_WRAPPERS)
}

/// `isComponentName`: the label starts with a capital letter.
pub fn is_component_name(label: Option<&str>) -> bool {
    label
        .and_then(|label| label.chars().next())
        .is_some_and(|first| first.is_ascii_uppercase())
}

/// `isHookName`.
pub fn is_hook_name(label: Option<&str>) -> bool {
    label.is_some_and(|label| HOOK_LABEL.is_match(label))
}

/// `isServerFile`.
pub fn is_server_file(filename: &str) -> bool {
    SERVER_FILE.is_match(filename)
}

/// `functionLabel`: the function's own name, else the name it is declared under, through `memo(...)`,
/// `forwardRef(...)` and `observer(...)` wrappers.
pub fn function_label(function: Node) -> Option<String> {
    if let Some(named) = name_of(function.node("id")) {
        return Some(named);
    }
    let mut owner = function.parent();
    while let Some(call) = owner.filter(|owner| owner.is("CallExpression")) {
        let wrapper = call
            .node("callee")
            .map(unwrapped)
            .and_then(|callee| name_of(Some(callee)));
        if !wrapper.is_some_and(|name| COMPONENT_WRAPPERS.contains(&name.as_str())) {
            return None;
        }
        owner = call.parent();
    }
    owner
        .filter(|owner| owner.is("VariableDeclarator"))
        .and_then(|declarator| name_of(declarator.node("id")))
}

/// `enclosingComponent`: the closest function around the node whose label is a component name.
pub fn enclosing_component(node: Node) -> Option<(Node, String)> {
    node.ancestors()
        .filter(|ancestor| is_function(*ancestor))
        .find_map(|function| {
            function_label(function)
                .filter(|label| is_component_name(Some(label)))
                .map(|label| (function, label))
        })
}
