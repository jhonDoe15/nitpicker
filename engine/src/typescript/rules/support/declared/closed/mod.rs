//! `closed/closed-types.mts`: whether a written type allows only the fields or the values its declaration lists,
//! followed through names and imports.
mod constants;

use self::constants::{element_type, lists_literals, written_constant};
use super::{Declared, Module, annotation_of, declaration_of};
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::urls::values::string_value;

const MAX_STEPS: usize = 12;
const SAME_FIELDS: [&str; 5] = ["Readonly", "Partial", "Required", "Pick", "Omit"];
const SAME_VALUES: [&str; 3] = ["Exclude", "Extract", "NonNullable"];
const EMPTY_TYPES: [&str; 3] = ["TSUndefinedKeyword", "TSNullKeyword", "TSNeverKeyword"];

#[derive(Clone, Copy, PartialEq)]
enum Wanted<'w> {
    Fields,
    /// The values of the field with this name.
    Field(&'w str),
    Values,
}

/// What is asked of a type, and how many more steps may be taken.
type Goal<'w> = (Wanted<'w>, usize);

fn without_index(members: &[Node]) -> bool {
    members.iter().all(|member| !member.is("TSIndexSignature"))
}

fn named(module: Module, name: Option<Node>, (wanted, left): Goal) -> bool {
    let Some(name) = name.filter(|name| name.is("Identifier")) else {
        return false;
    };
    let mut closed = false;
    declaration_of(module, name, &mut |declared| {
        let Declared::Here(module, definition) = declared else {
            return;
        };
        let node = definition.node;
        closed = match (node.kind(), wanted) {
            ("TSTypeAliasDeclaration", _) => node
                .node("typeAnnotation")
                .is_some_and(|stated| closed_type(module, stated, (wanted, left))),
            ("TSEnumDeclaration", Wanted::Values) => true,
            ("TSInterfaceDeclaration", Wanted::Fields | Wanted::Field(_)) => closed_type(module, node, (wanted, left)),
            _ => false,
        };
    });
    closed
}

fn interface(module: Module, node: Node, goal: Goal) -> bool {
    let members = node.node("body").map(|body| body.nodes("body")).unwrap_or_default();
    let bases = node.nodes("extends");
    let base_closed = |base: &Node| {
        goal.1 > 0
            && base.node("typeArguments").is_none()
            && named(module, base.node("expression"), (goal.0, goal.1 - 1))
    };
    without_index(&members) && members.len() + bases.len() > 0 && bases.iter().all(base_closed)
}

fn is_enum_member(module: Module, name: Node) -> bool {
    let Some(left) = name.node("left").filter(|left| left.is("Identifier")) else {
        return false;
    };
    let mut found = false;
    declaration_of(
        module,
        left,
        &mut |declared| {
            found = matches!(declared, Declared::Here(_, definition) if definition.node.is("TSEnumDeclaration"))
        },
    );
    found
}

fn reference(module: Module, node: Node, (wanted, left): Goal) -> bool {
    let name = node.node("typeName");
    if let Some(argument) = node
        .node("typeArguments")
        .and_then(|arguments| arguments.nodes("params").first().copied())
    {
        let kept: &[&str] = if wanted == Wanted::Values {
            &SAME_VALUES
        } else {
            &SAME_FIELDS
        };
        let name = name_of(name).unwrap_or_default();
        if name == "Record" && wanted == Wanted::Fields {
            return closed_type(module, argument, (Wanted::Values, left));
        }
        return kept.contains(&name.as_str()) && closed_type(module, argument, (wanted, left));
    }
    match name {
        Some(name) if name.is("TSQualifiedName") => wanted == Wanted::Values && is_enum_member(module, name),
        name => named(module, name, (wanted, left)),
    }
}

fn keys(module: Module, node: Node, left: usize) -> bool {
    let Some(of) = node
        .node("typeAnnotation")
        .filter(|_| node.text("operator").as_deref() == Some("keyof"))
    else {
        return false;
    };
    let mut closed = None;
    written_constant(module, of, &mut |module, written| {
        let listed = written.value.filter(|value| value.is("ObjectExpression"));
        let by_value = listed.map(|value| value.nodes("properties").iter().all(|property| property.is("Property")));
        closed = by_value.or_else(|| {
            written
                .stated
                .map(|stated| closed_type(module, stated, (Wanted::Fields, left)))
        });
    });
    closed.unwrap_or_else(|| closed_type(module, of, (Wanted::Fields, left)))
}

fn element(module: Module, owner: Node, left: usize) -> bool {
    let mut closed = false;
    written_constant(module, owner, &mut |module, written| {
        let stated = written.stated.filter(|_| !written.is_const).and_then(element_type);
        closed = stated.is_some_and(|element| closed_type(module, element, (Wanted::Values, left)));
    });
    closed
}

/// `accessStep`: `(typeof LIST)[number]`, `(typeof PLAN)[keyof typeof PLAN]` or `Event['kind']`.
fn accessed(module: Module, node: Node, left: usize) -> bool {
    let (Some(owner), Some(index)) = (
        node.node("objectType"),
        node.node("indexType").map(unparenthesized_type),
    ) else {
        return false;
    };
    let mut literals = false;
    written_constant(module, owner, &mut |_, written| literals = lists_literals(written));
    if literals {
        return true;
    }
    if index.is("TSNumberKeyword") {
        return element(module, owner, left);
    }
    let field = string_value(index.node("literal").filter(|_| index.is("TSLiteralType")));
    field.is_some_and(|field| closed_type(module, owner, (Wanted::Field(&field), left)))
}

fn closed_field(module: Module, members: &[Node], (field, left): (&str, usize)) -> bool {
    let is_field = |member: &&Node| {
        let key = member.node("key").filter(|_| member.is("TSPropertySignature"));
        key.and_then(|key| name_of(Some(key)).or_else(|| string_value(Some(key))))
            .as_deref()
            == Some(field)
    };
    let mut stated = members
        .iter()
        .filter(is_field)
        .filter_map(|member| annotation_of(*member));
    stated
        .next()
        .is_some_and(|stated| closed_type(module, stated, (Wanted::Values, left)))
}

fn closed_type(module: Module, node: Node, (wanted, left): Goal) -> bool {
    let node = unparenthesized_type(node);
    let Some(left) = left.checked_sub(1) else { return false };
    let all = |parts: Vec<Node>| parts.into_iter().all(|part| closed_type(module, part, (wanted, left)));
    match (node.kind(), wanted) {
        ("TSUnionType", _) => all(node
            .nodes("types")
            .into_iter()
            .filter(|part| !EMPTY_TYPES.contains(&part.kind()))
            .collect()),
        ("TSTypeReference", _) => reference(module, node, (wanted, left)),
        ("TSInterfaceDeclaration", Wanted::Fields) => interface(module, node, (wanted, left)),
        ("TSInterfaceDeclaration", Wanted::Field(field)) => closed_field(
            module,
            &node.node("body").map(|body| body.nodes("body")).unwrap_or_default(),
            (field, left),
        ),
        ("TSIntersectionType", Wanted::Fields | Wanted::Field(_)) | ("TSTemplateLiteralType", Wanted::Values) => {
            all(node.nodes("types"))
        }
        ("TSTypeLiteral", Wanted::Field(field)) => closed_field(module, &node.nodes("members"), (field, left)),
        ("TSTypeLiteral", Wanted::Fields) => {
            let members = node.nodes("members");
            !members.is_empty() && without_index(&members)
        }
        ("TSTypeOperator", Wanted::Values) => keys(module, node, left),
        ("TSIndexedAccessType", Wanted::Values) => accessed(module, node, left),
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
