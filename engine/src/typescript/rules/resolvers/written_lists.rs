//! The same names of `isListParent` from the checked file alone, for a file without type information.
use super::list_parents::{SCHEMA_DECORATORS, SDL_LIST};
use crate::typescript::rules::support::nodes::literal_text;
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashSet;

fn is_schema_decorator_call(arrow: Node) -> bool {
    let Some(call) = arrow.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("Identifier"))
        .and_then(|callee| callee.name());
    call.nodes("arguments").contains(&arrow)
        && callee.is_some_and(|name| SCHEMA_DECORATORS.contains(&name.as_ref()))
        && call.parent().is_some_and(|holder| holder.is("Decorator"))
}

fn decorated_list_name(node: Node) -> Option<String> {
    let arrow = Some(node).filter(|node| node.is("ArrowFunctionExpression") && is_schema_decorator_call(*node))?;
    let body = arrow.node("body").filter(|body| body.is("ArrayExpression"))?;
    match body.list("elements")[..] {
        [Some(only)] if only.is("Identifier") => only.name().map(|name| name.into_owned()),
        _ => None,
    }
}

fn cooked(quasi: Node) -> String {
    let Value::Node(index) = quasi.get("value") else {
        return String::new();
    };
    quasi
        .view
        .at(index)
        .text("cooked")
        .map(|text| text.into_owned())
        .unwrap_or_default()
}

fn written_text(node: Node) -> Option<String> {
    if node.is("TemplateLiteral") {
        return Some(
            node.nodes("quasis")
                .into_iter()
                .map(cooked)
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    literal_text(Some(node))
}

pub fn written_list_parents(program: Node) -> HashSet<String> {
    let mut names = HashSet::new();
    for node in program.subtree() {
        names.extend(decorated_list_name(node));
        if let Some(text) = written_text(node) {
            let listed = SDL_LIST.captures_iter(&text).filter_map(|found| found.get(1));
            names.extend(listed.map(|name| name.as_str().to_string()));
        }
    }
    names
}
