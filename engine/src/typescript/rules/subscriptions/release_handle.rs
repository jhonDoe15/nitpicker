//! `isReleaseHandle`: the call returns a function that takes no required argument and returns nothing, or an
//! object with such a `dispose` or `unsubscribe` method.
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind, type_flags};

const RELEASERS: [&str; 2] = ["dispose", "unsubscribe"];
const NOT_A_HANDLE: u32 = type_flags::ANY | type_flags::UNKNOWN | type_flags::NEVER;
const NOTHING: u32 = type_flags::VOID | type_flags::UNDEFINED;

fn returns_void_without_arguments(types: &mut Types, found: &Type) -> bool {
    let signatures = types.call_signatures(found);
    if signatures.is_empty() {
        return false;
    }
    signatures.iter().all(|signature| {
        let parameters = types.signature_parameters(signature);
        let plain = parameters.iter().all(|parameter| types.is_declared_optional(parameter));
        plain
            && types
                .return_type(signature)
                .is_some_and(|returned| returned.flags & NOTHING != 0)
    })
}

fn has_releaser(types: &mut Types, call: Node, part: &Type) -> bool {
    RELEASERS.iter().any(|name| {
        let Some(property) = types.property(part, name) else {
            return false;
        };
        let Some(found) = types.symbol_type_at(&property, call.start(), call.end()) else {
            return false;
        };
        returns_void_without_arguments(types, &found)
    })
}

/// Whether the type of the call is a handle that releases the subscription.
pub fn is_release_handle(types: &mut Types, call: Node) -> bool {
    let Some(found) = types.type_of_node(kind::CALL_EXPRESSION, call.start(), call.end()) else {
        return false;
    };
    let Some(plain) = types.non_nullable(&found) else {
        return false;
    };
    if plain.flags & NOT_A_HANDLE != 0 {
        return false;
    }
    let parts = if plain.flags & type_flags::UNION != 0 {
        types.parts(&plain).to_vec()
    } else {
        vec![plain]
    };
    parts
        .iter()
        .all(|part| has_releaser(types, call, part) || returns_void_without_arguments(types, part))
}
