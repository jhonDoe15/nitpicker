//! `rules/react/state/state-collections.mts`: which in-place methods a state value or a reducer's state parameter
//! has, from its type annotation or its initial value.
use crate::typescript::rules::signatures::unwrap;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const ASSERTIONS: [&str; 3] = ["TSAsExpression", "TSSatisfiesExpression", "TSTypeAssertion"];
const ARRAY: &[&str] = &["push", "pop", "shift", "unshift", "splice", "sort", "reverse", "fill", "copyWithin"];
const SET: &[&str] = &["add", "delete", "clear"];
const MAP: &[&str] = &["set", "delete", "clear"];

pub type Mutators = &'static [&'static str];

fn built_in(scopes: &Scopes, name: Node) -> Option<Mutators> {
    let text = name.name()?;
    if scopes.find_by_name(&text, name).is_some() {
        return None;
    }
    match text.as_ref() {
        "Array" => Some(ARRAY),
        "Set" => Some(SET),
        "Map" => Some(MAP),
        _ => None,
    }
}

/// The type under its parentheses, which typescript-estree does not keep as a node.
fn bare(mut node: Node) -> Node {
    while let Some(inner) = node.node("typeAnnotation").filter(|_| node.is("TSParenthesizedType")) {
        node = inner;
    }
    node
}

fn single_member(node: Node) -> Option<Node> {
    if !node.is("TSUnionType") {
        return None;
    }
    let members: Vec<Node> =
        node.nodes("types").into_iter().map(bare).filter(|member| !matches!(member.kind(), "TSNullKeyword" | "TSUndefinedKeyword")).collect();
    (members.len() == 1).then(|| members[0])
}

fn kind_of_type<'s>(scopes: &Scopes<'_, 's>, annotation: Option<Node<'s>>) -> Option<Mutators> {
    let mut target = bare(annotation?);
    while let Some(next) = single_member(target) {
        target = bare(next);
    }
    match target.kind() {
        "TSArrayType" | "TSTupleType" => Some(ARRAY),
        "TSTypeReference" => built_in(scopes, target.node("typeName")?),
        _ => None,
    }
}

fn expression_body(node: Node) -> Option<Node> {
    let body = node.node("body").filter(|body| node.is("ArrowFunctionExpression") && !body.is("BlockStatement"))?;
    Some(unwrap(body, &ASSERTIONS))
}

fn kind_of_value<'s>(scopes: &Scopes<'_, 's>, value: Option<Node<'s>>) -> Option<Mutators> {
    let mut plain = unwrap(value?, &ASSERTIONS);
    while let Some(next) = expression_body(plain) {
        plain = next;
    }
    match plain.kind() {
        "ArrayExpression" => Some(ARRAY),
        "NewExpression" => built_in(scopes, plain.node("callee")?),
        _ => None,
    }
}

/// `stateMutators`: from `useState<Type>(...)` first, else from the initial value.
pub fn state_mutators<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Mutators {
    let annotation = call.node("typeArguments").and_then(|arguments| arguments.list("params").first().copied().flatten());
    let value = call.list("arguments").first().copied().flatten();
    kind_of_type(scopes, annotation).or_else(|| kind_of_value(scopes, value)).unwrap_or(&[])
}

/// `parameterMutators`.
pub fn parameter_mutators<'s>(scopes: &Scopes<'_, 's>, parameter: Node<'s>) -> Mutators {
    let annotation = parameter.node("typeAnnotation").and_then(|annotation| annotation.node("typeAnnotation"));
    kind_of_type(scopes, annotation).unwrap_or(&[])
}
