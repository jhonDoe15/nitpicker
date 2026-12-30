//! `returnsFunction` and its helpers: whether a call returns a plain function nobody uses, and where its
//! declaration lives.
use super::is_void;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::kind;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

static REGISTRATIONS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^(sub|subscribe|on|once|add|addListener|addEventListener|listen|watch|observe|register|on[A-Z].*)$")
        .expect("pattern")
});
static CLEANUP_TYPES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^(Unsubscribe|Unsubscriber|Dispose|Disposer|Cleanup|Teardown)$").expect("pattern"));

fn callee_name(call: Node) -> String {
    let Some(callee) = call.node("callee") else {
        return String::new();
    };
    if callee.is("Identifier") {
        return callee.name().map_or_default(Cow::into_owned);
    }
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && property.is("Identifier"));
    property
        .and_then(|property| property.name())
        .map_or_default(Cow::into_owned)
}

fn is_function_node(node: Node) -> bool {
    node.is("ArrowFunctionExpression") || node.is("FunctionExpression")
}

pub fn returns_void(types: &mut Types, contextual: Option<Type>) -> bool {
    let Some(contextual) = contextual else { return false };
    for signature in types.call_signatures(&contextual) {
        if types
            .return_type(&signature)
            .is_some_and(|returned| is_void(returned.flags))
        {
            return true;
        }
    }
    false
}

fn is_void_thunk_signature(types: &mut Types, signature: &crate::typescript::types::server::Signature) -> bool {
    types.signature_parameters(signature).is_empty()
        && types
            .return_type(signature)
            .is_some_and(|returned| is_void(returned.flags))
}

fn takes_function_returning_void(types: &mut Types, call: Node) -> bool {
    for argument in call
        .nodes("arguments")
        .into_iter()
        .filter(|argument| is_function_node(*argument))
    {
        let Some(found) = types.type_at(argument.start(), argument.end()) else {
            continue;
        };
        for signature in types.call_signatures(&found) {
            let Some(returned) = types.return_type(&signature) else {
                continue;
            };
            for inner in types.call_signatures(&returned) {
                if is_void_thunk_signature(types, &inner) {
                    return true;
                }
            }
        }
    }
    false
}

fn takes_callback(types: &mut Types, call: Node) -> bool {
    for argument in call.nodes("arguments") {
        let Some(found) = types.type_at(argument.start(), argument.end()) else {
            continue;
        };
        if !types.call_signatures(&found).is_empty() {
            return true;
        }
    }
    false
}

fn is_void_thunk(types: &mut Types, returned: &Type) -> bool {
    let signatures = types.call_signatures(returned);
    signatures
        .first()
        .is_some_and(|signature| is_void_thunk_signature(types, signature))
}

fn is_plain_function(types: &mut Types, returned: &Type) -> bool {
    !types.call_signatures(returned).is_empty() && types.properties(returned).is_empty()
}

/// Whether the call drops a function: `None` when it does not, otherwise the path of the declaration of the
/// signature it resolves to (relative to the folder of the tsconfig), which the caller judges. What the call returns
/// comes first: few calls return a function, and the types of the arguments take the most work.
pub fn dropped(types: &mut Types, call: Node) -> Option<Option<String>> {
    if REGISTRATIONS.is_match(&callee_name(call)) {
        return None;
    }
    let returned = types.type_of_node(kind::CALL_EXPRESSION, call.start(), call.end())?;
    if !is_plain_function(types, &returned) || takes_function_returning_void(types, call) {
        return None;
    }
    let cleanup = types
        .alias_symbol(&returned)
        .is_some_and(|alias| CLEANUP_TYPES.is_match(&alias.name));
    if cleanup || (is_void_thunk(types, &returned) && takes_callback(types, call)) {
        return None;
    }
    let declaration = types.resolved_declaration(kind::CALL_EXPRESSION, call.start(), call.end());
    Some(declaration.and_then(|declaration| types.path_below_config(&declaration)))
}
