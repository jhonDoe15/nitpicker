//! `part-types.mts`: what the compiler says about a key part (a runtime string, an object, or neither), the name of
//! a receiver's type, and whether a type has a string index signature.
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags;
use regex::Regex;
use std::sync::LazyLock;

const CONVERSIONS: [&str; 3] = ["toString", "toFixed", "toLocaleString"];
const VALUE_OBJECTS: [&str; 8] = ["Date", "Array", "RegExp", "URL", "Error", "Boolean", "Number", "String"];
const NUMERIC: u32 = type_flags::NUMBER_LIKE | type_flags::BIG_INT_LIKE | type_flags::BOOLEAN_LIKE;

static SAFE_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[a-z0-9])(?:id|Id|ID|uuid|Uuid|hash|Hash|index|Index|idx|count|length)$|^(?:i|j|n)$")
        .expect("pattern")
});

#[derive(Clone, Copy, PartialEq)]
pub enum PartKind {
    Text,
    Object,
}

/// `calleeNameOf` of the part itself: its name, or the property of a plain member access.
fn part_name(part: Node) -> Option<String> {
    if part.is("Identifier") {
        return name_of(Some(part));
    }
    (part.is("MemberExpression") && !part.flag("computed"))
        .then(|| name_of(part.node("property")))
        .flatten()
}

fn converted_value(part: Node) -> Option<Option<Node>> {
    if !part.is("CallExpression") {
        return None;
    }
    let callee = part.node("callee")?;
    if callee.is("Identifier") && callee.name().as_deref() == Some("String") {
        return Some(part.list("arguments").first().copied().flatten());
    }
    let property = callee.node("property").filter(|property| property.is("Identifier"));
    let named = property
        .and_then(|property| property.name())
        .is_some_and(|name| CONVERSIONS.contains(&name.as_ref()));
    (callee.is("MemberExpression") && !callee.flag("computed") && named).then(|| callee.node("object"))
}

fn members(types: &mut Types, kind: &Type) -> Vec<Type> {
    if kind.flags & type_flags::UNION == 0 {
        vec![kind.clone()]
    } else {
        types.parts(kind).to_vec()
    }
}

/// `checker.getNonNullableType(getTypeAtLocation(node))`; refuses the file when the compiler gives no type.
pub fn non_nullable_at(types: &mut Types, node: Node) -> Option<Type> {
    let Some(found) = types.type_at(node.start(), node.end()) else {
        types.refuse("the compiler has no type for a lookup key or its receiver");
        return None;
    };
    types.non_nullable(&found)
}

fn kind_of_member(types: &mut Types, member: &Type) -> Option<PartKind> {
    if member.flags & type_flags::STRING != 0 {
        return Some(PartKind::Text);
    }
    if member.flags & type_flags::OBJECT == 0 {
        return None;
    }
    let name = if member.symbol.is_some() {
        types.symbol(member).map(|symbol| symbol.name.clone())
    } else {
        None
    };
    (!VALUE_OBJECTS.contains(&name.unwrap_or_default().as_str())).then_some(PartKind::Object)
}

/// `partKind`: whether a key part is a runtime string or an object, `None` when it is neither or safe.
pub fn part_kind(types: &mut Types, part: Node) -> Option<PartKind> {
    if SAFE_NAME.is_match(&part_name(part).unwrap_or_default()) {
        return None;
    }
    if let Some(Some(converted)) = converted_value(part) {
        let inner = non_nullable_at(types, converted)?;
        if members(types, &inner).iter().all(|member| member.flags & NUMERIC != 0) {
            return None;
        }
    }
    let kind = non_nullable_at(types, part)?;
    let kinds: Vec<Option<PartKind>> = members(types, &kind)
        .iter()
        .map(|member| kind_of_member(types, member))
        .collect();
    if kinds.contains(&Some(PartKind::Object)) {
        Some(PartKind::Object)
    } else {
        kinds.into_iter().flatten().next()
    }
}

/// `receiverTypeName`: the name of the symbol of a node's non-nullable type.
pub fn receiver_type_name(types: &mut Types, node: Node) -> Option<String> {
    let kind = non_nullable_at(types, node)?;
    if kind.symbol.is_none() {
        return None;
    }
    types.symbol(&kind).map(|symbol| symbol.name.clone())
}

/// `hasStringIndex`: the node's non-nullable type has a string index signature and is not an array.
pub fn has_string_index(types: &mut Types, node: Node) -> bool {
    let Some(kind) = non_nullable_at(types, node) else {
        return false;
    };
    !types.is_array_type(&kind) && types.string_index_type(&kind).is_some()
}
