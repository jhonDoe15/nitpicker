//! Where code takes the props out of an element it is given: `child.props`, `child['props']` or a pattern.
use super::reads::{Reads, is_named, object_reads, pattern_reads, reads_from, uses_of};
use super::syntax::{literal_key_name, unwrap_expression};
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;

/// What `{ props }` or `{ props: { title } }` takes out of an element. A component's own props come from `this`.
fn taken_props(table: &NodeTable, element: u32) -> Option<Reads> {
    let name = table.child(element, "name")?;
    let key = table.child(element, "propertyName").unwrap_or(name);
    let holder = table.parent(element).and_then(|pattern| table.parent(pattern))?;
    let own = table
        .child(holder, "initializer")
        .is_some_and(|value| table.kind(value) == K::THIS_KEYWORD);
    if own || table.child(element, "dotDotDotToken").is_some() || literal_key_name(table, key)? != "props" {
        return None;
    }
    let mut reads = Reads::default();
    match table.kind(name) {
        K::OBJECT_BINDING_PATTERN => pattern_reads(table, name, &mut reads),
        _ => reads = reads_from(table, name, uses_of(table, element, name)),
    }
    Some(reads)
}

/// The props of an element that `node` reads.
pub fn element_reads(table: &NodeTable, node: u32) -> Option<Reads> {
    let named = match table.kind(node) {
        K::PROPERTY_ACCESS_EXPRESSION => is_named(table, table.child(node, "name")?, "props"),
        K::ELEMENT_ACCESS_EXPRESSION => {
            let key = unwrap_expression(table, table.child(node, "argumentExpression")?);
            table.kind(key) != K::IDENTIFIER && literal_key_name(table, key).as_deref() == Some("props")
        }
        K::BINDING_ELEMENT => return taken_props(table, node),
        _ => return None,
    };
    let own = table
        .child(node, "expression")
        .is_some_and(|owner| table.kind(owner) == K::THIS_KEYWORD);
    (named && !own).then(|| object_reads(table, node))
}
