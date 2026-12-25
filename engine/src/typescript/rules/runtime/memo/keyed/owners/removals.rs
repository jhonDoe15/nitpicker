//! Ported from `keyed/owners/removals.mts`: whether a removal runs only when the owner is closed or reset by a test.
use crate::typescript::rules::lifecycles::close_scopes::{function_name, is_close_name};
use crate::typescript::rules::runtime::memo::clears::is_on_rejection_path;
use crate::typescript::rules::support::nodes::{is_function, name_of, unwrap_expression};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

static TEST_RESET: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)for_?tests?(?:ing)?$").expect("pattern"));

fn own_callee(call: Node) -> Option<String> {
    let callee = unwrap_expression(call.node("callee")?);
    if callee.is("Identifier") {
        return name_of(Some(callee));
    }
    let own = callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee.node("object").is_some_and(|object| object.is("ThisExpression"));
    own.then(|| name_of(callee.node("property"))).flatten()
}

fn runs_on_rejection(container: Node, names: &[String]) -> bool {
    container.descendants().into_iter().any(|node| {
        node.is("CallExpression")
            && own_callee(node).is_some_and(|name| names.contains(&name))
            && is_on_rejection_path(node)
    })
}

pub fn removes_only_at_the_end(removal: Node, container: Node) -> bool {
    let names: Vec<String> = removal
        .ancestors()
        .filter(|ancestor| is_function(*ancestor))
        .filter_map(function_name)
        .collect();
    names
        .iter()
        .any(|name| is_close_name(Some(name)) || TEST_RESET.is_match(name))
        && !runs_on_rejection(container, &names)
}
