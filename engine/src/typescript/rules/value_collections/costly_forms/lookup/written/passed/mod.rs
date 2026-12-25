//! `written/passed-values.mts`: a list followed back to where it is written: through constants of this file and of
//! others, the items of a list, the members of an object, and the arguments that every caller gives.
mod names;

use super::growth::is_grown_anywhere;
use super::ways::{ANY_MEMBER, Asked, At, Next, Search, every_way};
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name, unwrapped};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::declared::{Declared, Module, constant_value, declaration_of};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::runs::returned_expression;
use names::identifier_step;

const SAME_ITEMS: &[&str] = &["filter", "reverse", "slice", "toReversed", "toSorted"];
const CLIMBING: &[&str] = &["ancestor", "chain", "climb"];

fn key_of(property: Node) -> Option<String> {
    name_of(
        property
            .node("key")
            .filter(|_| property.is("Property") && !property.flag("computed")),
    )
}

fn object_step<'v>(at: &At<'v>, object: Node<'v>) -> Next<'v> {
    let properties = object.nodes("properties");
    if properties.is_empty() || properties.iter().any(|property| key_of(*property).is_none()) {
        return None;
    }
    let Some((wanted, path)) = at.path.split_first() else {
        return Some(Vec::new());
    };
    let read = properties
        .into_iter()
        .filter(|property| wanted == ANY_MEMBER || key_of(*property).as_ref() == Some(wanted));
    let values: Vec<At> = read
        .filter_map(|property| property.node("value"))
        .map(|node| At {
            node,
            path: path.to_vec(),
        })
        .collect();
    (!values.is_empty()).then_some(values)
}

fn array_step<'v>(at: &At<'v>, list: Node<'v>) -> Next<'v> {
    let written: Option<Vec<Node>> = list
        .list("elements")
        .into_iter()
        .map(|item| item.filter(|item| !item.is("SpreadElement")))
        .collect();
    let items = written.filter(|items| !items.is_empty())?;
    let Some((wanted, path)) = at.path.split_first() else {
        return Some(Vec::new());
    };
    (wanted == ANY_MEMBER).then(|| {
        items
            .into_iter()
            .map(|node| At {
                node,
                path: path.to_vec(),
            })
            .collect()
    })
}

fn reads_parent(function: Node) -> bool {
    let item = name_of(function.list("params").first().copied().flatten());
    let Some(returned) = returned_expression(Some(function)).filter(|_| item.is_some()) else {
        return false;
    };
    let ways = if returned.is("ConditionalExpression") {
        vec![returned.node("consequent"), returned.node("alternate")]
    } else {
        vec![Some(returned)]
    };
    ways.into_iter()
        .flatten()
        .any(|way| member_name(way).as_deref() == Some("parent") && name_of(way.node("object")) == item)
}

/// `climbsParents`: a helper that lists the ancestors of a node, which are as few as the code is deep.
fn climbs_parents(call: Node) -> bool {
    let callee = call.node("callee").filter(|callee| callee.is("Identifier"));
    let name = name_of(callee).unwrap_or_default().to_lowercase();
    CLIMBING.iter().any(|climbing| name.contains(climbing))
        && call
            .nodes("arguments")
            .into_iter()
            .any(|argument| is_function(argument) && reads_parent(argument))
}

fn call_step<'v>(at: &At<'v>, call: Node<'v>) -> Next<'v> {
    let Some(member) = called_member(call) else {
        return (at.path.is_empty() && climbs_parents(call)).then(Vec::new);
    };
    let name = member_name(member).unwrap_or_default();
    let object = member.node("object")?;
    let same = |node: Node<'v>| {
        Some(vec![At {
            node,
            path: at.path.clone(),
        }])
    };
    if name_of(Some(object)).as_deref() == Some("Object") {
        let reads = name == "values" || (matches!(name.as_str(), "entries" | "keys") && at.path.is_empty());
        return same(call.nodes("arguments").first().copied().filter(|_| reads)?);
    }
    let keeps = SAME_ITEMS.contains(&name.as_str()) || (name == "map" && at.path.is_empty());
    if keeps { same(object) } else { None }
}

/// `importedStep`: what a name of another file is set to, read in that file. The outer `None` says that nothing is known
/// of the name there.
fn imported_step<'v>(search: Search, node: Node, path: &[String]) -> Option<Next<'v>> {
    let mut short = None;
    declaration_of(search.module, node, &mut |declared| {
        let Declared::Here(place, definition) = declared else {
            return;
        };
        let value = constant_value(definition).filter(|_| !is_grown_anywhere(place.scopes, definition.name));
        short = value.map(|node| {
            follows_short(
                place,
                At {
                    node,
                    path: path.to_vec(),
                },
                search.asked,
            )
        });
    });
    short.map(|short| short.then(Vec::new))
}

/// `isGrownFrom`: whether anything read from the same name grows, as in `pages.LIST.push(..)`.
fn is_grown_from(search: Search, member: Node) -> bool {
    let mut root = member;
    while let Some(object) = root.node("object").filter(|_| root.is("MemberExpression")) {
        root = unwrapped(object);
    }
    root.is("Identifier")
        && variable_of(search.module.scopes, root).is_some()
        && is_grown_anywhere(search.module.scopes, root)
}

fn member_step<'v>(search: Search<'_, '_, 'v, '_>, at: &At<'v>, member: Node<'v>) -> Next<'v> {
    if let Some(next) = (!is_grown_from(search, member))
        .then(|| imported_step(search, member, &at.path))
        .flatten()
    {
        return next;
    }
    let read = member_name(member)
        .filter(|_| !member.flag("computed"))
        .unwrap_or_else(|| ANY_MEMBER.to_string());
    let path = std::iter::once(read).chain(at.path.iter().cloned()).collect();
    Some(vec![At {
        node: member.node("object")?,
        path,
    }])
}

fn value_step<'v>(search: Search<'_, '_, 'v, '_>, at: &At<'v>) -> Next<'v> {
    let node = unwrapped(at.node);
    match node.kind() {
        "Identifier" => identifier_step(search, at, node),
        "MemberExpression" => member_step(search, at, node),
        "CallExpression" => call_step(at, node),
        "ArrayExpression" => array_step(at, node),
        "ObjectExpression" => object_step(at, node),
        "ConditionalExpression" => {
            let way = |key: &str| {
                Some(At {
                    node: node.node(key)?,
                    path: at.path.clone(),
                })
            };
            Some(vec![way("consequent")?, way("alternate")?])
        }
        _ => None,
    }
}

fn follows_short<'v>(module: Module<'_, '_, 'v>, start: At<'v>, asked: &Asked) -> bool {
    let search = Search { module, asked };
    every_way(start, search, &|at| value_step(search, at))
}

/// `isPassedShort`.
pub fn is_passed_short<'v>(module: Module<'_, '_, 'v>, node: Node<'v>) -> bool {
    follows_short(module, At { node, path: Vec::new() }, &Asked::default())
}
