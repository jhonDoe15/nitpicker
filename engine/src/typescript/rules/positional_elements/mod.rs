//! `no-unchecked-positional-element`: in JavaScript without types, an element taken by position from an array of a
//! parameter (`const [first] = node.children`, `({ args: [a] }) => ...`) and used without a test.
mod comments;
mod usage;

use crate::typescript::rules::Context;
use crate::typescript::rules::handlers::walk::{enclosing_function, is_function};
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use comments::Comments;
use std::collections::HashSet;
use usage::{is_callback, is_guard, is_unchecked, returned_element_use, uses_of};

const RULE: &str = "no-unchecked-positional-element";
const PLAIN_SCRIPTS: [&str; 3] = [".js", ".mjs", ".cjs"];
const TREE_LISTS: [&str; 3] = ["children", "namedChildren", "childNodes"];

fn message(name: &str) -> String {
    format!(
        "The element \"{name}\" is taken from an array of a parameter by position and used without a test. The function does not control the length of that array, so the element can be undefined (a converted parser error node, a missing child) and the failure shows up later, far from the cause. Test it for undefined, give it a default, or skip the item."
    )
}

fn member_root_name(node: Node) -> Option<String> {
    let mut root = node;
    while root.is("MemberExpression") && !root.flag("optional") {
        root = root.node("object")?;
    }
    if root == node || !root.is("Identifier") {
        None
    } else {
        name_of(Some(root))
    }
}

fn parameter_names(function: Node) -> HashSet<String> {
    function
        .nodes("params")
        .into_iter()
        .filter(|param| param.is("Identifier"))
        .filter_map(|param| name_of(Some(param)))
        .collect()
}

fn is_fixed_shape(pattern: Node) -> bool {
    pattern.nodes("elements").len() >= 2
}

fn plain_member_root(node: Node) -> Option<String> {
    let mut current = node;
    while current.is("MemberExpression") {
        if current.flag("computed") || current.flag("optional") {
            return None;
        }
        current = current.node("object")?;
    }
    if current.is("Identifier") {
        name_of(Some(current))
    } else {
        None
    }
}

fn nested_array_patterns(root: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    let mut index = 0;
    while index < pending.len() {
        let node = pending[index];
        index += 1;
        if node.is("ArrayPattern") {
            found.push(node);
        }
        if node.is("ObjectPattern") {
            pending.extend(
                node.nodes("properties")
                    .into_iter()
                    .filter(|property| property.is("Property"))
                    .filter_map(|property| property.node("value")),
            );
        }
    }
    found
}

fn from_parameter(function: Node) -> bool {
    let owner = enclosing_function(function);
    let root = function
        .parent()
        .and_then(|call| call.node("callee"))
        .and_then(|callee| callee.node("object"))
        .and_then(member_root_name);
    matches!((owner, root), (Some(owner), Some(root)) if parameter_names(owner).contains(&root))
}

fn array_patterns_of(function: Node) -> Vec<Node> {
    let params = function.nodes("params");
    let mut found: Vec<Node> = params
        .iter()
        .filter(|param| param.is("ObjectPattern"))
        .flat_map(|param| nested_array_patterns(*param))
        .collect();
    if let Some(first) = params.first().filter(|first| first.is("ArrayPattern"))
        && is_callback(function)
        && from_parameter(function)
    {
        found.push(*first);
    }
    found
}

/// `useOfElement`: the first unchecked use, unless some use tests the element.
fn use_of_element<'s>(scopes: &Scopes<'_, 's>, element: Node<'s>, function: Option<Node<'s>>) -> Option<Node<'s>> {
    let references = uses_of(scopes, element);
    if references.iter().any(|reference| is_guard(reference.identifier)) {
        return None;
    }
    let direct = references
        .iter()
        .find(|reference| is_unchecked(reference.identifier))
        .map(|reference| reference.identifier);
    match (direct, function) {
        (Some(_), _) | (None, None) => direct,
        (None, Some(function)) => returned_element_use(scopes, function, &references),
    }
}

fn check_elements<'s>(
    scopes: &Scopes<'_, 's>,
    pattern: Node<'s>,
    function: Option<Node<'s>>,
    found: &mut Vec<(u32, u32, String)>,
) {
    for element in pattern
        .list("elements")
        .into_iter()
        .flatten()
        .filter(|element| element.is("Identifier"))
    {
        if let Some(found_use) = use_of_element(scopes, element, function) {
            found.push((
                found_use.start(),
                found_use.end(),
                message(&element.name().unwrap_or_default()),
            ));
        }
    }
}

fn lists_parameter(id: Node, init: Node, owner: Node) -> bool {
    let property = if init.flag("computed") {
        None
    } else {
        name_of(init.node("property"))
    };
    match (plain_member_root(init), property) {
        (Some(root), Some(property)) => {
            parameter_names(owner).contains(&root) && !(is_fixed_shape(id) && !TREE_LISTS.contains(&property.as_str()))
        }
        _ => false,
    }
}

fn parameter_list_pattern<'s>(comments: &Comments, declarator: Node<'s>) -> Option<Node<'s>> {
    let id = declarator.node("id").filter(|id| id.is("ArrayPattern"))?;
    let init = declarator.node("init").filter(|init| init.is("MemberExpression"))?;
    let owner = enclosing_function(declarator)?;
    if comments.is_tuple(declarator) {
        return None;
    }
    lists_parameter(id, init, owner).then_some(id)
}

/// `path.extname(filename).toLowerCase()`.
fn extension(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    base.rfind('.')
        .filter(|dot| *dot > 0)
        .map(|dot| base[dot..].to_lowercase())
        .unwrap_or_default()
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let file = context.file;
    if !PLAIN_SCRIPTS.contains(&extension(file.path).as_str()) || file.text.contains("@ts-check") {
        return;
    }
    let comments = Comments::of(file);
    let mut found = Vec::new();
    for node in view.nodes() {
        if is_function(node) {
            if comments.is_tuple(node) {
                continue;
            }
            for pattern in array_patterns_of(node)
                .into_iter()
                .filter(|pattern| !is_fixed_shape(*pattern))
            {
                check_elements(scopes, pattern, Some(node), &mut found);
            }
        } else if node.is("VariableDeclarator")
            && let Some(pattern) = parameter_list_pattern(&comments, node)
        {
            check_elements(scopes, pattern, None, &mut found);
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
