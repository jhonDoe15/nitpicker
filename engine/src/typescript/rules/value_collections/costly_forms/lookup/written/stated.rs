//! `written/stated-types.mts`: whether the type a list is stated with fixes how many items it has.
use super::ways::{ANY_MEMBER, Asked, At, Next, Search, every_way};
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::declared::{Declared, Module, declaration_of};
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::Node;

const SYNTAX_LISTS: &[&str] = &["decorators", "elementTypes", "parameters", "params", "typeParameters"];
const SYNTAX_PACKAGES: &[&str] = &["@babel/types", "estree", "typescript"];

/// `isSyntaxNode`: a type of a package that describes source code, where a list holds what someone wrote by hand.
fn is_syntax_node(module: Module, name: Node) -> bool {
    let mut root = name;
    while let Some(left) = root.node("left").filter(|_| root.is("TSQualifiedName")) {
        root = left;
    }
    let mut syntax = false;
    declaration_of(module, root, &mut |declared| {
        let Declared::Library(from) = declared else { return };
        syntax = from.starts_with("@typescript-eslint/") || SYNTAX_PACKAGES.contains(&from);
    });
    syntax
}

fn member_types<'v>(at: &At<'v>, members: Vec<Node<'v>>) -> Next<'v> {
    let (wanted, path) = at.path.split_first()?;
    let wanted =
        |member: &Node| member.is("TSPropertySignature") && name_of(member.node("key")).as_ref() == Some(wanted);
    let node = members
        .into_iter()
        .find(wanted)?
        .node("typeAnnotation")?
        .node("typeAnnotation")?;
    Some(vec![At {
        node,
        path: path.to_vec(),
    }])
}

fn element_types<'v>(at: &At<'v>, elements: Vec<Node<'v>>) -> Next<'v> {
    let (_, path) = at.path.split_first().filter(|(wanted, _)| *wanted == ANY_MEMBER)?;
    Some(
        elements
            .into_iter()
            .map(|node| At {
                node,
                path: path.to_vec(),
            })
            .collect(),
    )
}

fn tuple_type<'v>(at: &At<'v>) -> Next<'v> {
    let elements = at.node.nodes("elementTypes");
    if elements.iter().any(|element| element.is("TSRestType")) {
        return None;
    }
    if at.path.is_empty() {
        Some(Vec::new())
    } else {
        element_types(at, elements)
    }
}

fn declared_type(search: Search, name: Node, path: &[String]) -> bool {
    let mut found = None;
    declaration_of(search.module, name, &mut |declared| {
        let Declared::Here(module, definition) = declared else {
            return;
        };
        let node = definition.node;
        let stated = match node.kind() {
            "TSTypeAliasDeclaration" => node.node("typeAnnotation").map(|node| At {
                node,
                path: path.to_vec(),
            }),
            "TSInterfaceDeclaration" => {
                let members = node.node("body").map(|body| body.nodes("body")).unwrap_or_default();
                member_types(
                    &At {
                        node,
                        path: path.to_vec(),
                    },
                    members,
                )
                .and_then(|mut next| next.pop())
            }
            _ => None,
        };
        found = Some(stated.is_some_and(|at| is_stated_short(module, at, search.asked)));
    });
    found.unwrap_or_else(|| {
        matches!(path, [list] if SYNTAX_LISTS.contains(&list.as_str())) && is_syntax_node(search.module, name)
    })
}

fn referred_type<'v>(search: Search<'_, '_, 'v, '_>, at: &At<'v>) -> Next<'v> {
    let name = at.node.node("typeName")?;
    let arguments = at
        .node
        .node("typeArguments")
        .map(|given| given.nodes("params"))
        .unwrap_or_default();
    let Some(argument) = arguments.first().copied() else {
        return declared_type(search, name, &at.path).then(Vec::new);
    };
    match name_of(Some(name)).as_deref() {
        Some("Readonly") => Some(vec![At {
            node: argument,
            path: at.path.clone(),
        }]),
        Some("Array" | "ReadonlyArray") => element_types(at, vec![argument]),
        _ => None,
    }
}

/// `statedStep`.
fn stated_step<'v>(search: Search<'_, '_, 'v, '_>, at: &At<'v>) -> Next<'v> {
    let at = &At {
        node: unparenthesized_type(at.node),
        path: at.path.clone(),
    };
    let same = |node: Node<'v>| At {
        node,
        path: at.path.clone(),
    };
    match at.node.kind() {
        "TSUnionType" => {
            let absent = |node: &Node| node.is("TSNullKeyword") || node.is("TSUndefinedKeyword");
            let present: Vec<At> = at
                .node
                .nodes("types")
                .into_iter()
                .filter(|node| !absent(node))
                .map(same)
                .collect();
            (!present.is_empty()).then_some(present)
        }
        "TSTypeReference" => referred_type(search, at),
        "TSTypeOperator" => {
            let readonly = at.node.text("operator").as_deref() == Some("readonly");
            Some(vec![same(at.node.node("typeAnnotation").filter(|_| readonly)?)])
        }
        "TSTupleType" => tuple_type(at),
        "TSArrayType" => element_types(at, vec![at.node.node("elementType")?]),
        "TSTypeLiteral" => member_types(at, at.node.nodes("members")),
        _ => None,
    }
}

pub fn is_stated_short<'v>(module: Module<'_, '_, 'v>, start: At<'v>, asked: &Asked) -> bool {
    let search = Search { module, asked };
    every_way(start, search, &|at| stated_step(search, at))
}
