//! `no-repeated-keyed-scan`, `no-filtered-positional-pairing` and `keyed-reads.mts`: a collection read by key, and
//! whether a part of the code reads what changes from pass to pass.
pub mod filled;
pub mod filtered;
pub mod guards;
pub mod key_loops;
pub mod keyed_scan;
pub mod pairing;
pub mod positional;

use crate::typescript::rules::repeated_runs::invariance::invariant_in;
use crate::typescript::rules::repeated_runs::{called_member, member_name, some_node};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator, plain};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

pub struct KeyedRead<'v> {
    pub map: Node<'v>,
    pub key: Node<'v>,
}

fn without_fallback(node: Node) -> Node {
    let value = plain(node);
    let fallback = value.is("LogicalExpression") && matches!(value.text("operator").as_deref(), Some("??" | "||"));
    if fallback {
        value.node("left").map_or(value, plain)
    } else {
        value
    }
}

fn direct_read(node: Node) -> Option<KeyedRead> {
    let value = without_fallback(node);
    let arguments = value.list("arguments");
    if !value.is("CallExpression") || arguments.len() != 1 {
        return None;
    }
    let member = called_member(value).filter(|member| member_name(*member).as_deref() == Some("get"))?;
    Some(KeyedRead {
        map: member.node("object")?,
        key: arguments[0]?,
    })
}

/// `keyedRead`: `map.get(key)`, directly or through a `const`.
pub fn keyed_read<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<KeyedRead<'s>> {
    let value = plain(node);
    if !value.is("Identifier") {
        return direct_read(value);
    }
    let declarator = first_def(scopes, value)?.node;
    if !is_const_declarator(declarator) {
        return None;
    }
    direct_read(declarator.node("init")?)
}

fn declared_within(scopes: &Scopes, node: Node, area: Node) -> bool {
    first_def(scopes, node).is_some_and(|definition| area.contains(definition.name))
}

fn changes_within(scopes: &Scopes, node: Node, area: Node) -> bool {
    let Some(symbol) = variable_of(scopes, node) else {
        return false;
    };
    let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    scopes.references(symbol).iter().any(|reference| {
        reference.write && !names.contains(&reference.identifier) && area.contains(reference.identifier)
    })
}

/// `readsLoopState`: a name declared in the loop outside the read, or one the loop writes.
pub fn reads_loop_state(scopes: &Scopes, read: Node, repeat: Node) -> bool {
    some_node(read, &mut |identifier| {
        identifier.is("Identifier")
            && ((declared_within(scopes, identifier, repeat) && !declared_within(scopes, identifier, read))
                || changes_within(scopes, identifier, repeat))
    })
}

/// `isRepeatingKey`: a key worked out from the loop's state, read from a collection that stays the same.
pub fn is_repeating_key(scopes: &Scopes, read: &KeyedRead, repeat: Node) -> bool {
    !plain(read.key).is("Identifier")
        && invariant_in(scopes, read.map, repeat)
        && reads_loop_state(scopes, read.key, repeat)
}
