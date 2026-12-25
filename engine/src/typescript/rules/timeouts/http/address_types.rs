//! `forms/address-types.mts`: an argument that the file itself shows to be an address and no options.
use crate::typescript::rules::security_values::{defs, unwrapped};
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

fn is_url(name: Option<Node>) -> bool {
    name.and_then(|name| name.name()).as_deref() == Some("URL")
}

fn is_address_type(stated: Node) -> bool {
    let stated = unparenthesized_type(stated);
    stated.is("TSStringKeyword") || (stated.is("TSTypeReference") && is_url(stated.node("typeName")))
}

/// `isWrittenAddress`: `new URL(...)`, or a name declared with the type `string`, `URL` or a union of only those.
pub fn is_written_address<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    let target = unwrapped(node);
    if target.is("NewExpression") {
        return is_url(target.node("callee"));
    }
    if !target.is("Identifier") {
        return false;
    }
    let definitions = defs(scopes, target);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    let declares =
        matches!(definition.kind, DefKind::Parameter | DefKind::Variable) && definition.name.is("Identifier");
    let stated = definition
        .name
        .node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"))
        .map(unparenthesized_type);
    stated.filter(|_| declares).is_some_and(|stated| {
        if stated.is("TSUnionType") {
            stated.nodes("types").into_iter().all(is_address_type)
        } else {
            is_address_type(stated)
        }
    })
}
