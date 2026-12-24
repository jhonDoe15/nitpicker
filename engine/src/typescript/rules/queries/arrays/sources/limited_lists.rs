//! `arrays/sources/limited-lists.mts`: whether the list gets its limit where it comes from: a query with a limit,
//! a schema with a maximum or callers that pass one chunk.
use super::super::bounds::same_size_source;
use super::chunk_callers::{only_gets_chunks, sole_definition};
use super::fixed_lists::is_imported_constant;
use super::parsed_lists::parses_limited_list;
use crate::typescript::rules::queries::chains::{Step, chain_steps};
use crate::typescript::rules::queries::libraries::QueryScope;
use crate::typescript::rules::security_values::{is_function_node, member_name, resolve_constant, static_key, unwrapped};
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

const LIMITS: [&str; 2] = ["limit", "take"];
const SIZES: [&str; 2] = ["length", "size"];
const FIND: &str = "find";
const GROWING: &str = "flatMap";
const MAX_ORIGINS: usize = 12;

struct Origin<'s> {
    node: Node<'s>,
    path: Vec<String>,
}

fn named(name: Option<&str>, names: &[&str]) -> bool {
    name.is_some_and(|name| names.contains(&name))
}

fn is_limit(node: Option<Node>) -> bool {
    let Some(target) = node.map(unwrapped).filter(|target| !is_function_node(*target)) else { return false };
    let nothing = is_identifier(Some(target), "undefined") || (target.is("Literal") && target.text("raw").as_deref() == Some("null"));
    !nothing && !target.descendants().into_iter().any(|child| child.is("MemberExpression") && named(member_name(child).as_deref(), &SIZES))
}

fn limits_options<'s>(scope: &QueryScope<'_, '_, 's>, step: &Step<'s>) -> bool {
    step.call.nodes("arguments").into_iter().any(|argument| {
        let options = resolve_constant(scope.module.scopes, Some(argument)).map(unwrapped).filter(|options| options.is("ObjectExpression"));
        let limit = options.and_then(|options| options.nodes("properties").into_iter().find(|property| named(static_key(*property).as_deref(), &LIMITS)));
        is_limit(limit.and_then(|limit| limit.node("value")))
    })
}

fn is_limited_query<'s>(scope: &QueryScope<'_, '_, 's>, call: Node<'s>) -> bool {
    let steps = chain_steps(call).steps;
    let limited = steps.iter().any(|step| {
        let name = step.name.as_deref();
        (named(name, &LIMITS) && is_limit(step.call.nodes("arguments").first().copied()))
            || (name.is_some_and(|name| name.starts_with(FIND)) && limits_options(scope, step))
    });
    limited && !steps.iter().any(|step| named(step.name.as_deref(), &["then", GROWING]))
}

fn pattern_path(name: Node, declarator: Node) -> Option<Vec<String>> {
    let mut path = Vec::new();
    let mut child = name;
    for parent in name.ancestors() {
        if parent == declarator {
            return Some(path);
        }
        match parent.kind() {
            "Property" => path.insert(0, static_key(parent).unwrap_or_default()),
            "ArrayPattern" => {
                let index = parent.list("elements").iter().position(|element| *element == Some(child))?;
                path.insert(0, index.to_string());
            }
            "ObjectPattern" | "AssignmentPattern" => {}
            _ => return None,
        }
        child = parent;
    }
    None
}

fn declared_origin<'s>(scope: &QueryScope<'_, '_, 's>, name: Node<'s>, path: Vec<String>) -> Option<Origin<'s>> {
    let definition = sole_definition(scope.module.scopes, name).filter(|definition| definition.kind == DefKind::Variable)?;
    definition.node.parent().filter(|declaration| declaration.text("kind").as_deref() == Some("const"))?;
    let mut inside = pattern_path(definition.name, definition.node)?;
    inside.extend(path);
    Some(Origin { node: definition.node.node("init")?, path: inside })
}

fn is_empty_list(node: Option<Node>) -> bool {
    node.map(unwrapped).is_some_and(|target| target.is("ArrayExpression") && target.list("elements").is_empty())
}

fn other_choice(node: Node) -> Option<Node> {
    if node.is("LogicalExpression") {
        return node.node("left").filter(|_| is_empty_list(node.node("right")));
    }
    if !node.is("ConditionalExpression") {
        return None;
    }
    let (consequent, alternate) = (node.node("consequent"), node.node("alternate"));
    if is_empty_list(alternate) {
        return consequent;
    }
    alternate.filter(|_| is_empty_list(consequent))
}

fn parallel_origin<'s>(node: Node<'s>, path: &[String]) -> Option<Origin<'s>> {
    let callee = node.node("callee").map(unwrapped).filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    let all = is_identifier(callee.node("object").map(unwrapped), "Promise") && member_name(callee).as_deref() == Some("all");
    let list = node.nodes("arguments").first().copied().map(unwrapped).filter(|list| all && list.is("ArrayExpression"))?;
    let (index, rest) = path.split_first()?;
    let element = list.list("elements").get(index.parse::<usize>().ok()?).copied().flatten()?;
    Some(Origin { node: element, path: rest.to_vec() })
}

fn kept_origin(node: Node) -> Option<Node> {
    let growing = node.is("CallExpression") && chain_steps(node).steps.last().is_some_and(|step| step.name.as_deref() == Some(GROWING));
    if growing { None } else { same_size_source(node) }
}

fn origin_of<'s>(scope: &QueryScope<'_, '_, 's>, Origin { node, path }: Origin<'s>) -> Option<Origin<'s>> {
    match node.kind() {
        "AwaitExpression" => Some(Origin { node: node.node("argument")?, path }),
        "Identifier" => declared_origin(scope, node, path),
        "MemberExpression" => {
            let mut inside = vec![member_name(node)?];
            inside.extend(path);
            Some(Origin { node: node.node("object")?, path: inside })
        }
        _ => match other_choice(node).or_else(|| if path.is_empty() { kept_origin(node) } else { None }) {
            Some(chosen) => Some(Origin { node: chosen, path }),
            None => parallel_origin(node, &path),
        },
    }
}

fn is_limited_origin<'s>(scope: &QueryScope<'_, '_, 's>, Origin { node, path }: &Origin<'s>) -> bool {
    if path.is_empty() && is_imported_constant(scope.module.scopes, *node) {
        return true;
    }
    if node.is("Identifier") {
        return path.is_empty() && only_gets_chunks(scope.module.scopes, *node);
    }
    node.is("CallExpression") && ((path.is_empty() && is_limited_query(scope, *node)) || parses_limited_list(scope, *node, path))
}

/// `isLimitedList`.
pub fn is_limited_list<'s>(scope: &QueryScope<'_, '_, 's>, array: Node<'s>) -> bool {
    let mut origin = Origin { node: unwrapped(array), path: Vec::new() };
    for _ in 0..MAX_ORIGINS {
        if is_limited_origin(scope, &origin) {
            return true;
        }
        let Some(next) = origin_of(scope, origin) else { return false };
        origin = Origin { node: unwrapped(next.node), path: next.path };
    }
    false
}
