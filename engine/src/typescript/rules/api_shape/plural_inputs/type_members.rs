//! `type-members`: the optional members of a type, each branch of its unions and named types taken apart.
use super::{Input, InputSet, set_input};
use crate::typescript::rules::support::nodes::unparenthesized_type;

use crate::typescript::rules::persistence::orm_bindings::static_key_name;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const MAX_EXPANSIONS: usize = 200;

pub type Declarations<'v> = HashMap<String, Node<'v>>;

fn is_expanding(node: Node) -> bool {
    matches!(node.kind(), "TSUnionType" | "TSIntersectionType" | "TSTypeReference")
}

fn element_type(declared: Node) -> Option<Node> {
    let operand = declared
        .node("typeAnnotation")
        .filter(|_| declared.is("TSTypeOperator") && declared.text("operator").as_deref() == Some("readonly"));
    let kind = operand.map_or(declared, unparenthesized_type);
    if kind.is("TSArrayType") {
        return kind.node("elementType").map(unparenthesized_type);
    }
    let name = kind
        .node("typeName")
        .filter(|name| name.is("Identifier"))
        .and_then(|name| name.name());
    if kind.is("TSTypeReference") && name.is_some_and(|name| name == "Array" || name == "ReadonlyArray") {
        return kind
            .node("typeArguments")
            .and_then(|arguments| arguments.nodes("params").first().copied())
            .map(unparenthesized_type);
    }
    None
}

fn without_empty(annotation: Node) -> Node {
    if !annotation.is("TSUnionType") {
        return annotation;
    }
    let kept: Vec<Node> = annotation
        .nodes("types")
        .into_iter()
        .map(unparenthesized_type)
        .filter(|kind| !kind.is("TSUndefinedKeyword") && !kind.is("TSNullKeyword"))
        .collect();
    if kept.len() == 1 { kept[0] } else { annotation }
}

/// `typedInput`: the declared type with `undefined` and `null` taken out, and its element when it is a list.
pub fn typed_input<'v>(declared: Node<'v>, node: Node<'v>, text: &str) -> Input<'v> {
    let annotation = without_empty(unparenthesized_type(declared));
    let slice = |item: Node| text[item.start() as usize..item.end() as usize].to_string();
    Input {
        node,
        start: super::super::identifier_start(node, text),
        text: slice(annotation),
        element: element_type(annotation).map(slice),
    }
}

fn members_of(node: Node) -> Vec<Node> {
    match node.kind() {
        "TSTypeLiteral" => node.nodes("members"),
        "TSInterfaceBody" => node.nodes("body"),
        _ => Vec::new(),
    }
}

fn expansions_of<'v>(node: Node<'v>, declarations: &Declarations<'v>) -> Vec<Vec<Node<'v>>> {
    match node.kind() {
        "TSUnionType" => node
            .nodes("types")
            .into_iter()
            .map(|kind| vec![unparenthesized_type(kind)])
            .collect(),
        "TSIntersectionType" => vec![node.nodes("types").into_iter().map(unparenthesized_type).collect()],
        _ => {
            let name = node
                .node("typeName")
                .filter(|name| name.is("Identifier"))
                .and_then(|name| name.name());
            vec![
                name.and_then(|name| declarations.get(name.as_ref()).copied())
                    .into_iter()
                    .collect(),
            ]
        }
    }
}

fn branches_of<'v>(root: Node<'v>, declarations: &Declarations<'v>) -> Vec<Vec<Node<'v>>> {
    let mut branches = Vec::new();
    let mut pending: Vec<Vec<Node<'v>>> = vec![vec![unparenthesized_type(root)]];
    let mut index = 0;
    while index < pending.len() {
        if pending.len() > MAX_EXPANSIONS {
            break;
        }
        let nodes = pending[index].clone();
        index += 1;
        let Some(at) = nodes.iter().position(|node| is_expanding(*node)) else {
            branches.push(nodes.into_iter().flat_map(members_of).collect());
            continue;
        };
        let rest: Vec<Node> = nodes
            .iter()
            .enumerate()
            .filter(|(position, _)| *position != at)
            .map(|(_, node)| *node)
            .collect();
        for expansion in expansions_of(nodes[at], declarations) {
            pending.push(rest.iter().copied().chain(expansion).collect());
        }
    }
    branches
}

fn optional_members<'v>(members: &[Node<'v>], text: &str) -> InputSet<'v> {
    let mut inputs = InputSet::new();
    for member in members.iter().filter(|member| member.is("TSPropertySignature")) {
        let annotation = member
            .node("typeAnnotation")
            .and_then(|annotation| annotation.node("typeAnnotation"));
        let (Some(name), Some(annotation)) = (static_key_name(*member), annotation) else {
            continue;
        };
        if member.flag("optional") {
            set_input(&mut inputs, name, typed_input(annotation, *member, text));
        }
    }
    inputs
}

/// `memberInputSets`: the optional members of each branch of a type.
pub fn member_input_sets<'v>(kind: Node<'v>, declarations: &Declarations<'v>, text: &str) -> Vec<InputSet<'v>> {
    branches_of(kind, declarations)
        .iter()
        .map(|members| optional_members(members, text))
        .collect()
}
