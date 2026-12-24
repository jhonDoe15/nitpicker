//! `closed/closed-types.mts`: whether a written type allows only the fields or the values its declaration lists,
//! followed through names and imports.
use super::{Declared, Module, constant_value, declaration_of};
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::{Node};

const MAX_STEPS: usize = 12;
const SAME_FIELDS: [&str; 5] = ["Readonly", "Partial", "Required", "Pick", "Omit"];
const SAME_VALUES: [&str; 3] = ["Exclude", "Extract", "NonNullable"];
const EMPTY_TYPES: [&str; 3] = ["TSUndefinedKeyword", "TSNullKeyword", "TSNeverKeyword"];

#[derive(Clone, Copy, PartialEq)]
enum Wanted {
    Fields,
    Values,
}

/// What is asked of a type, and how many more steps may be taken.
type Goal = (Wanted, usize);

fn without_index(members: &[Node]) -> bool {
    members.iter().all(|member| !member.is("TSIndexSignature"))
}

fn named(module: Module, name: Option<Node>, (wanted, left): Goal) -> bool {
    let Some(name) = name.filter(|name| name.is("Identifier")) else { return false };
    let mut closed = false;
    declaration_of(module, name, &mut |declared| {
        let Declared::Here(module, definition) = declared else { return };
        let node = definition.node;
        closed = match (node.kind(), wanted) {
            ("TSTypeAliasDeclaration", _) => node.node("typeAnnotation").is_some_and(|stated| closed_type(module, stated, (wanted, left))),
            ("TSEnumDeclaration", Wanted::Values) => true,
            ("TSInterfaceDeclaration", Wanted::Fields) => closed_type(module, node, (wanted, left)),
            _ => false,
        };
    });
    closed
}

fn interface(module: Module, node: Node, goal: Goal) -> bool {
    let members = node.node("body").map(|body| body.nodes("body")).unwrap_or_default();
    let bases = node.nodes("extends");
    let base_closed = |base: &Node| goal.1 > 0 && base.node("typeArguments").is_none() && named(module, base.node("expression"), (goal.0, goal.1 - 1));
    without_index(&members) && members.len() + bases.len() > 0 && bases.iter().all(base_closed)
}

fn is_enum_member(module: Module, name: Node) -> bool {
    let Some(left) = name.node("left").filter(|left| left.is("Identifier")) else { return false };
    let mut found = false;
    declaration_of(module, left, &mut |declared| found = matches!(declared, Declared::Here(_, definition) if definition.node.is("TSEnumDeclaration")));
    found
}

fn reference(module: Module, node: Node, (wanted, left): Goal) -> bool {
    let name = node.node("typeName");
    if let Some(argument) = node.node("typeArguments").and_then(|arguments| arguments.nodes("params").first().copied()) {
        let kept: &[&str] = if wanted == Wanted::Fields { &SAME_FIELDS } else { &SAME_VALUES };
        return name_of(name).is_some_and(|name| kept.contains(&name.as_str())) && closed_type(module, argument, (wanted, left));
    }
    match name {
        Some(name) if name.is("TSQualifiedName") => wanted == Wanted::Values && is_enum_member(module, name),
        name => named(module, name, (wanted, left)),
    }
}

/// Whether `typeof NAME` names a constant whose written value passes `test`; `None` when it names none.
fn constant_passes(module: Module, node: Option<Node>, test: &dyn Fn(Node) -> Option<bool>) -> Option<bool> {
    let name = node.map(unparenthesized_type).filter(|node| node.is("TSTypeQuery"))?.node("exprName").filter(|name| name.is("Identifier"))?;
    let mut answer = None;
    declaration_of(module, name, &mut |declared| {
        let Declared::Here(_, definition) = declared else { return };
        let value = constant_value(definition);
        let written = value.and_then(|value| if matches!(value.kind(), "TSAsExpression" | "TSSatisfiesExpression") { value.node("expression") } else { Some(value) });
        answer = written.and_then(test);
    });
    answer
}

fn keys(module: Module, node: Node, left: usize) -> bool {
    let Some(of) = node.node("typeAnnotation").filter(|_| node.text("operator").as_deref() == Some("keyof")) else { return false };
    let listed = |value: Node| value.is("ObjectExpression").then(|| value.nodes("properties").iter().all(|property| property.is("Property")));
    constant_passes(module, Some(of), &listed).unwrap_or_else(|| closed_type(module, of, (Wanted::Fields, left)))
}

fn element(module: Module, node: Node) -> bool {
    let literals = |value: Node| value.is("ArrayExpression").then(|| value.list("elements").iter().all(|element| element.is_some_and(|element| element.is("Literal"))));
    let by_number = node.node("indexType").is_some_and(|index| unparenthesized_type(index).is("TSNumberKeyword"));
    by_number && constant_passes(module, node.node("objectType"), &literals).unwrap_or(false)
}

fn closed_type(module: Module, node: Node, (wanted, left): Goal) -> bool {
    let node = unparenthesized_type(node);
    let Some(left) = left.checked_sub(1) else { return false };
    let all = |parts: Vec<Node>| parts.into_iter().all(|part| closed_type(module, part, (wanted, left)));
    match (node.kind(), wanted) {
        ("TSUnionType", _) => all(node.nodes("types").into_iter().filter(|part| !EMPTY_TYPES.contains(&part.kind())).collect()),
        ("TSTypeReference", _) => reference(module, node, (wanted, left)),
        ("TSInterfaceDeclaration", Wanted::Fields) => interface(module, node, (wanted, left)),
        ("TSIntersectionType", Wanted::Fields) => all(node.nodes("types")),
        ("TSTypeLiteral", Wanted::Fields) => {
            let members = node.nodes("members");
            !members.is_empty() && without_index(&members)
        }
        ("TSTypeOperator", Wanted::Values) => keys(module, node, left),
        ("TSIndexedAccessType", Wanted::Values) => element(module, node),
        ("TSBooleanKeyword" | "TSLiteralType", Wanted::Values) => true,
        (kind, Wanted::Values) => EMPTY_TYPES.contains(&kind),
        _ => false,
    }
}

/// `hasFixedFields`: an object type without an index signature, whose fields are all known.
pub fn has_fixed_fields(module: Module, node: Node) -> bool {
    closed_type(module, node, (Wanted::Fields, MAX_STEPS + 1))
}

/// `hasFixedValues`: a union of literals, an enum, a boolean, the keys of a type with fixed fields, or a name for one.
pub fn has_fixed_values(module: Module, node: Node) -> bool {
    closed_type(module, node, (Wanted::Values, MAX_STEPS + 1))
}
