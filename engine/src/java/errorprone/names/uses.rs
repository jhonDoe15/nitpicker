//! How often and where a file names each class.
use super::super::{Context, values};
use super::chains::{CHAINS, named_class};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{ancestor, children, parent};
use std::collections::HashMap;
use tree_sitter::Node;

/// The names of a file by one key (what is written, or the class), each with its other sides and their places, in the
/// order they are first met.
#[derive(Default)]
pub struct Uses<'t> {
    pub order: Vec<String>,
    pub rows: HashMap<String, Vec<(String, Vec<Node<'t>>)>>,
}

impl<'t> Uses<'t> {
    /// Adds a use as often as javac's tree holds it.
    pub fn add(&mut self, key: String, other: String, at: Node<'t>) {
        if !self.rows.contains_key(&key) {
            self.order.push(key.clone());
        }
        let row = self.rows.entry(key).or_default();
        let cell = if let Some(at) = row.iter().position(|(known, _)| *known == other) {
            at
        } else {
            row.push((other, Vec::new()));
            row.len() - 1
        };
        let times = visits(at) * if anonymous_type(at) { 2 } else { 1 };
        row[cell].1.extend(std::iter::repeat_n(at, times));
    }
}

/// What holds a name that may stand for a class, outside the declarations of `outside`.
pub fn holder<'t>(part: Node<'t>, outside: &[&str]) -> Option<Node<'t>> {
    let is_name = CHAINS.contains(&part.tag()) || matches!(part.tag(), "identifier" | "type_identifier");
    if !is_name || ancestor(part, outside).is_some() {
        return None;
    }
    let holder = parent(part)?;
    let is_member = CHAINS.contains(&holder.kind()) && holder.named_child(0) != Some(part);
    let referenced = holder.kind() == "method_reference" && holder.named_child(0) == Some(part);
    let names_class = part.tag() != "identifier"
        || referenced
        || values::value_name(part)
        || matches!(holder.tag(), "annotation" | "marker_annotation");
    (!is_member && names_class).then_some(holder)
}

/// Whether the name around a name stands for a class of its own.
pub fn is_qualifier(context: &Context, holder: Node) -> bool {
    CHAINS.contains(&holder.kind()) && named_class(context, holder).is_some()
}

/// How often javac's tree holds this type: declarators of one declaration share their type, and a record with a
/// compact constructor gives each component's type to the field and to the parameter.
pub fn visits(at: Node) -> usize {
    let component = ancestor(at, &["record_declaration", "block", "class_body"]).is_some_and(|holder| {
        holder.kind() == "record_declaration"
            && holder
                .child_by_field_name("parameters")
                .is_some_and(|list| list.end_byte() >= at.end_byte())
            && holder.child_by_field_name("body").is_some_and(|body| {
                children(body)
                    .iter()
                    .any(|member| member.kind() == "compact_constructor_declaration")
            })
    });
    if component {
        return 2;
    }
    ancestor(at, &["field_declaration", "local_variable_declaration"])
        .filter(|holder| {
            holder
                .child_by_field_name("type")
                .is_some_and(|kind| kind.start_byte() <= at.start_byte() && at.end_byte() <= kind.end_byte())
        })
        .map_or(1, |holder| {
            children(holder)
                .into_iter()
                .filter(|part| part.kind() == "variable_declarator")
                .count()
                .max(1)
        })
}

fn anonymous_type(part: Node) -> bool {
    ancestor(part, &["object_creation_expression", "block", "class_body"]).is_some_and(|holder| {
        holder.kind() == "object_creation_expression"
            && children(holder).iter().any(|child| child.kind() == "class_body")
            && holder
                .child_by_field_name("type")
                .is_some_and(|kind| kind.start_byte() <= part.start_byte() && part.end_byte() <= kind.end_byte())
    })
}
