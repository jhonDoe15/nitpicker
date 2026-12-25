//! Why a truthiness test loses a valid value: the value's type is a type parameter, names `""` or `false`, or the
//! project writes `""`, `0` or `false` to what the value names.
use super::falsy_sites::is_set_to_falsy;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::type_flags as f;
use std::rc::Rc;

const NULLISH: u32 = f::NULL | f::UNDEFINED | f::VOID;
const BOOLEAN: u32 = f::BOOLEAN | f::BOOLEAN_LITERAL;

#[derive(Clone, Copy)]
pub enum Evidence {
    Generic,
    Literal,
    Assigned,
}

impl Evidence {
    /// `phraseFor`.
    pub fn phrase(self) -> &'static str {
        match self {
            Evidence::Generic => "its type is a type parameter, so `0`, `\"\"` and `false` are valid values",
            Evidence::Literal => "its type names `\"\"` or `false` as a valid value",
            Evidence::Assigned => {
                "`\"\"`, `0` or `false` is assigned or passed for it elsewhere in the project or its tests"
            }
        }
    }
}

/// `partsOf`: the members of a union, or the type itself.
fn parts_of(types: &mut Types, kind: &Type) -> Vec<Type> {
    if kind.flags & f::UNION == 0 {
        vec![kind.clone()]
    } else {
        types.parts(kind).to_vec()
    }
}

fn present_parts(types: &mut Types, kind: &Type) -> (Vec<Type>, usize) {
    let parts = parts_of(types, kind);
    let all = parts.len();
    (
        parts.into_iter().filter(|part| part.flags & NULLISH == 0).collect(),
        all,
    )
}

fn is_empty_text(part: &Type) -> bool {
    part.value.as_ref().and_then(|value| value.as_str()) == Some("")
}

fn is_false(part: &Type) -> bool {
    part.intrinsic_name.as_deref() == Some("false")
        || part.value.as_ref().and_then(serde_json::Value::as_bool) == Some(false)
}

/// `isUnconstrained`: a type parameter with no constraint, or `unknown` as its constraint.
fn is_unconstrained(types: &mut Types, part: &Type) -> bool {
    part.flags & f::TYPE_PARAMETER != 0
        && types
            .base_constraint(part)
            .is_none_or(|constraint| constraint.flags & f::UNKNOWN != 0)
}

fn can_be_falsy(types: &mut Types, part: &Type) -> bool {
    if part.flags & f::STRING != 0 {
        return true;
    }
    if part.flags & f::STRING_LITERAL != 0 {
        return is_empty_text(part);
    }
    if part.flags & BOOLEAN != 0 {
        return part.flags & f::BOOLEAN_LITERAL == 0 || is_false(part);
    }
    is_unconstrained(types, part)
}

fn is_plain_part(types: &mut Types, part: &Type) -> bool {
    part.flags & (f::STRING | f::STRING_LITERAL | BOOLEAN) != 0 || is_unconstrained(types, part)
}

/// `isPresenceType`: a string, a boolean or an unconstrained type parameter that may be missing.
fn is_presence_type(types: &mut Types, kind: &Type) -> bool {
    let (present, all) = present_parts(types, kind);
    let missable = present.len() < all || present.iter().any(|part| is_unconstrained(types, part));
    missable
        && !present.is_empty()
        && present.iter().all(|part| is_plain_part(types, part))
        && present.iter().any(|part| can_be_falsy(types, part))
}

/// `isBooleanOnly`.
pub fn is_boolean_only(types: &mut Types, kind: &Type) -> bool {
    let (present, _) = present_parts(types, kind);
    !present.is_empty() && present.iter().all(|part| part.flags & BOOLEAN != 0)
}

fn is_falsy_literal_part(part: &Type, others: &[Type]) -> bool {
    if part.flags & f::STRING_LITERAL != 0 {
        return is_empty_text(part);
    }
    part.flags & f::BOOLEAN_LITERAL != 0
        && is_false(part)
        && others.iter().any(|other| other.flags & f::BOOLEAN_LITERAL == 0)
}

fn type_evidence(types: &mut Types, kind: &Type) -> Option<Evidence> {
    let (present, _) = present_parts(types, kind);
    if present.iter().any(|part| part.flags & f::TYPE_PARAMETER != 0) {
        return Some(Evidence::Generic);
    }
    present
        .iter()
        .any(|part| is_falsy_literal_part(part, &present))
        .then_some(Evidence::Literal)
}

/// `typeEvidenceOf`.
pub fn type_evidence_of(types: &mut Types, kind: &Type) -> Option<Evidence> {
    if is_presence_type(types, kind) {
        type_evidence(types, kind)
    } else {
        None
    }
}

/// `symbolOf`: the symbol at the member name of a member read, or at the node.
fn symbol_place(node: Node) -> Node {
    let target = if node.is("ChainExpression") {
        node.node("expression").unwrap_or(node)
    } else {
        node
    };
    if target.is("MemberExpression") {
        target.node("property").unwrap_or(target)
    } else {
        target
    }
}

/// `getSymbolAtLocation`: a read through an index signature has the signature's symbol, as in the plugin.
fn symbol_at(types: &mut Types, handle: &str) -> Option<Rc<Symbol>> {
    let found = types.session.symbol_at(handle);
    types.answered(found)
}

/// `nodeEvidenceOf`.
pub fn node_evidence_of(types: &mut Types, node: Node) -> Option<Evidence> {
    let kind = types.type_at(node.start(), node.end())?;
    if !is_presence_type(types, &kind) {
        return None;
    }
    if let Some(found) = type_evidence(types, &kind) {
        return Some(found);
    }
    let place = symbol_place(node);
    let symbol = types
        .handle_at(None, place.start(), place.end())
        .and_then(|handle| symbol_at(types, &handle));
    is_set_to_falsy(types, symbol.as_deref()).then_some(Evidence::Assigned)
}
