//! `growth/closed-keys.mts`: whether the written key type of a collection allows only a few keys: a closed list of
//! values, or the classes of the program.
use super::collections::Binding;
use crate::typescript::rules::support::declared::closed::has_fixed_values;
use crate::typescript::rules::support::declared::{Declared, Module, annotation_of, constant_value, declaration_of};
use crate::typescript::rules::support::nodes::{name_of, unparenthesized_type, unwrap_expression};
use crate::typescript::rules::support::view::Node;

const MAX_STEPS: usize = 12;
const KEYED_TYPES: [&str; 3] = ["Map", "Set", "Record"];
const CLASS_TYPE_NAMES: [&str; 6] = [
    "Function",
    "Type",
    "Constructor",
    "Class",
    "EntityTarget",
    "EntityClass",
];
const CLASS_VALUES: [&str; 6] = [
    "ClassDeclaration",
    "ClassExpression",
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "Literal",
];

fn last_name(name: Node) -> Option<String> {
    name_of(if name.is("TSQualifiedName") {
        name.node("right")
    } else {
        Some(name)
    })
}

fn makes_objects(members: &[Node]) -> bool {
    members
        .iter()
        .any(|member| member.is("TSConstructSignatureDeclaration"))
}

fn is_class_interface(node: Node) -> bool {
    let members = node.node("body").map(|body| body.nodes("body")).unwrap_or_default();
    let of_function = |base: &Node| name_of(base.node("expression")).as_deref() == Some("Function");
    node.is("TSInterfaceDeclaration") && (makes_objects(&members) || node.nodes("extends").iter().any(of_function))
}

/// A name that is not declared in the project is a class type by its name alone.
fn named_key(module: Module, name: Node, left: usize) -> bool {
    let mut closed = false;
    declaration_of(module, name, &mut |declared| {
        let Declared::Here(module, definition) = declared else {
            closed = last_name(name).is_some_and(|name| CLASS_TYPE_NAMES.contains(&name.as_str()));
            return;
        };
        let stated = definition
            .node
            .node("typeAnnotation")
            .filter(|_| definition.node.is("TSTypeAliasDeclaration"));
        closed = stated.map_or_else(
            || is_class_interface(definition.node),
            |stated| closed_key(module, stated, left),
        );
    });
    closed
}

/// `queryStep`: `typeof NAME`, one key when the name holds a class, a function or a literal.
fn queried_key(module: Module, name: Node, left: usize) -> bool {
    let mut closed = false;
    declaration_of(module, name, &mut |declared| {
        let Declared::Here(module, definition) = declared else {
            closed = true;
            return;
        };
        closed = annotation_of(definition.name).map_or_else(
            || CLASS_VALUES.contains(&constant_value(definition).unwrap_or(definition.node).kind()),
            |stated| closed_key(module, stated, left),
        );
    });
    closed
}

fn closed_key(module: Module, node: Node, left: usize) -> bool {
    let node = unparenthesized_type(node);
    let Some(left) = left.checked_sub(1) else { return false };
    match node.kind() {
        "TSUnionType" => node
            .nodes("types")
            .into_iter()
            .all(|part| closed_key(module, part, left)),
        "TSConstructorType" => true,
        "TSTypeQuery" => node
            .node("exprName")
            .is_some_and(|name| queried_key(module, name, left)),
        "TSTypeLiteral" => makes_objects(&node.nodes("members")),
        "TSTypeReference" => {
            has_fixed_values(module, node) || node.node("typeName").is_some_and(|name| named_key(module, name, left))
        }
        _ => has_fixed_values(module, node),
    }
}

fn first_argument<'v>(node: Node<'v>, name: Option<Node<'v>>) -> Option<Node<'v>> {
    let keyed = name_of(name).is_some_and(|name| KEYED_TYPES.contains(&name.as_str()));
    node.node("typeArguments")
        .filter(|_| keyed)?
        .nodes("params")
        .first()
        .copied()
}

fn constructed_key(value: Option<Node>) -> Option<Node> {
    let made = value.map(unwrap_expression).filter(|made| made.is("NewExpression"))?;
    first_argument(made, made.node("callee"))
}

fn annotated_key(annotated: Option<Node>) -> Option<Node> {
    let stated = annotated?
        .node("typeAnnotation")?
        .node("typeAnnotation")
        .filter(|stated| stated.is("TSTypeReference"))?;
    first_argument(stated, stated.node("typeName"))
}

fn written_key<'v>(node: Node<'v>) -> Option<Node<'v>> {
    match node.kind() {
        "AssignmentExpression" => constructed_key(node.node("right")),
        "PropertyDefinition" => constructed_key(node.node("value")).or_else(|| annotated_key(Some(node))),
        _ => constructed_key(node.node("init")).or_else(|| annotated_key(node.node("id"))),
    }
}

pub fn has_closed_keys(module: Module, binding: &Binding) -> bool {
    written_key(binding.node).is_some_and(|key| closed_key(module, key, MAX_STEPS + 1))
}
