//! Rules about merging maps whose values are collections. Shared here: `collection-values.mts` of the ESLint
//! plugin, whether a variable is declared as a map or record of collections.
pub mod replacing_merge;

use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const COLLECTIONS: &[&str] = &[
    "Array",
    "Map",
    "ReadonlyArray",
    "ReadonlyMap",
    "ReadonlySet",
    "Record",
    "Set",
];
const KEYED: &[&str] = &["Map", "ReadonlyMap", "Record"];

/// `unwrapped` of `syntax-views.mts`: under optional chains, `!` and `as` only.
pub fn nullish_unwrapped(node: Node) -> Node {
    unwrap(node, &["ChainExpression", "TSNonNullExpression", "TSAsExpression"])
}

/// typescript-estree drops the parentheses around a type; the engine view keeps them.
fn bare(node: Node) -> Node {
    let mut current = node;
    while let Some(inner) = current
        .node("typeAnnotation")
        .filter(|_| current.is("TSParenthesizedType"))
    {
        current = inner;
    }
    current
}

fn type_name(node: Option<Node>) -> Option<String> {
    let name = node
        .filter(|node| node.is("TSTypeReference"))?
        .node("typeName")
        .filter(|name| name.is("Identifier"))?;
    name.name().map(|name| name.into_owned())
}

fn is_collection_type(node: Option<Node>) -> bool {
    let mut inner = node.map(bare);
    while let Some(operator) = inner.filter(|current| current.is("TSTypeOperator")) {
        inner = operator.node("typeAnnotation").map(bare);
    }
    inner.is_some_and(|inner| inner.is("TSArrayType"))
        || type_name(inner).is_some_and(|name| COLLECTIONS.contains(&name.as_str()))
}

fn value_type<'v>(name: Option<String>, arguments: Option<Node<'v>>) -> Option<Node<'v>> {
    let params = arguments?.nodes("params");
    let keyed = name.is_some_and(|name| KEYED.contains(&name.as_str()));
    if keyed && params.len() == 2 {
        Some(bare(params[1]))
    } else {
        None
    }
}

fn declared_value_type(declarator: Node) -> Option<Node> {
    let annotation = declarator
        .node("id")
        .and_then(|id| id.node("typeAnnotation"))
        .and_then(|annotation| annotation.node("typeAnnotation"))
        .map(bare);
    if let Some(annotation) = annotation.filter(|annotation| annotation.is("TSTypeReference")) {
        return value_type(type_name(Some(annotation)), annotation.node("typeArguments"));
    }
    let init = nullish_unwrapped(declarator.node("init")?);
    let callee = init
        .node("callee")
        .filter(|callee| init.is("NewExpression") && callee.is("Identifier"))?;
    value_type(callee.name().map(|name| name.into_owned()), init.node("typeArguments"))
}

/// `collectionValuedTarget`: the declarator of a variable declared as a map or record whose values are collections.
pub fn collection_valued_target<'s>(scopes: &Scopes<'_, 's>, target: Node<'s>) -> Option<Node<'s>> {
    let value = Some(nullish_unwrapped(target)).filter(|value| value.is("Identifier"))?;
    let declarator = scopes.defs(variable_of(scopes, value)?).into_iter().next()?.node;
    (declarator.is("VariableDeclarator") && is_collection_type(declared_value_type(declarator))).then_some(declarator)
}
