//! Conditions on a list: a real array, without holes, and not one written out in the code.
use super::super::Facts;
use super::callbacks::{declared_function, result_of};
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator, is_global};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags;
use std::collections::HashSet;

/// Methods whose result has a hole where the list has one.
const HOLE_KEEPERS: [&str; 6] = ["concat", "map", "reverse", "slice", "sort", "splice"];
const EMPTY: u32 =
    type_flags::UNDEFINED | type_flags::VOID | type_flags::ANY | type_flags::UNKNOWN | type_flags::TYPE_PARAMETER;

fn arrays(types: &mut Types, node: Node) -> Option<Vec<Type>> {
    let kinds = types.non_nullable_members(node.start(), node.end())?;
    (!kinds.is_empty() && kinds.iter().all(|kind| types.is_array_type(kind))).then_some(kinds)
}

pub fn is_array(facts: Facts, node: Node) -> bool {
    arrays(&mut facts.types.borrow_mut(), node).is_some()
}

fn has_full_elements(facts: Facts, node: Node) -> bool {
    let mut types = facts.types.borrow_mut();
    let Some(kinds) = arrays(&mut types, node) else { return false };
    let elements: Vec<Type> = kinds.iter().flat_map(|kind| types.type_arguments(kind)).collect();
    !elements.is_empty()
        && elements.iter().all(|element| types.parts(element).iter().all(|part| part.flags & EMPTY == 0))
}

fn is_array_constructor(facts: Facts, node: Node) -> bool {
    let callee = node.node("callee").filter(|_| node.is("NewExpression") || node.is("CallExpression"));
    callee.is_some_and(|callee| callee.name().as_deref() == Some("Array") && is_global(facts.scopes, callee))
}

/// Follows a list through names, fields and functions of the file to what makes a hole in it. Each is looked at once.
struct Holes<'a> {
    facts: Facts<'a>,
    seen: HashSet<String>,
}

impl<'a> Holes<'a> {
    /// `new Array(3)`, `Array(3)` or `[1, , 2]`, or an expression that hands on a list with holes.
    fn are_made(&mut self, node: Node<'a>) -> bool {
        let value = unwrapped(node);
        if is_array_constructor(self.facts, value) {
            return true;
        }
        match value.kind() {
            "ArrayExpression" => value.list("elements").contains(&None),
            "Identifier" => self.are_in_name(value),
            "MemberExpression" => self.are_in_field(value),
            "ConditionalExpression" => self.are_in_any(value, &["consequent", "alternate"]),
            "LogicalExpression" => self.are_in_any(value, &["left", "right"]),
            "ChainExpression" | "TSSatisfiesExpression" => self.are_in_any(value, &["expression"]),
            "CallExpression" => self.are_kept(value),
            _ => false,
        }
    }

    fn are_in_any(&mut self, node: Node<'a>, keys: &[&str]) -> bool {
        keys.iter().filter_map(|key| node.node(key)).any(|part| self.are_made(part))
    }

    fn are_in_name(&mut self, name: Node<'a>) -> bool {
        let facts = self.facts;
        let Some(symbol) = variable_of(facts.scopes, name) else { return false };
        let place = facts.scopes.defs(symbol).first().map(|definition| definition.name.start());
        if !self.seen.insert(format!("name {place:?}")) {
            return false;
        }
        let references = facts.scopes.references(symbol);
        references.iter().any(|reference| is_hole_write(facts, reference.identifier))
            || facts.values_of(name).into_iter().any(|value| self.are_made(value))
    }

    /// Whether the file makes a hole in any field of this name, or gives it a list with one.
    fn are_in_field(&mut self, member: Node<'a>) -> bool {
        let Some(name) = member_name(member) else { return true };
        if !self.seen.insert(format!("field {name}")) {
            return false;
        }
        let facts = self.facts;
        let mut fields = member.view.nodes().filter(|node| node.is("MemberExpression"));
        fields.any(|field| member_name(field).as_ref() == Some(&name) && is_hole_write(facts, field))
            || facts.values_of_field(member, &name).into_iter().any(|value| self.are_made(value))
    }

    fn are_kept(&mut self, call: Node<'a>) -> bool {
        if let Some(member) = called_member(call) {
            let keeps = member_name(member).is_some_and(|name| HOLE_KEEPERS.contains(&name.as_str()));
            return keeps && self.are_in_any(member, &["object"]);
        }
        let function = call.node("callee").filter(|callee| callee.is("Identifier"));
        let function = function.and_then(|callee| declared_function(self.facts, callee));
        let result = function.filter(|function| self.seen.insert(format!("function {}", function.start())));
        result.and_then(result_of).is_some_and(|result| self.are_made(result))
    }
}

/// `list[i] = value`, `list.length = n` and `delete list[i]` can all leave a hole; `list.length = 0` cannot.
fn is_hole_write(facts: Facts, list: Node) -> bool {
    let member = list.parent().filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(list));
    let Some(member) = member else { return false };
    let is_length = member_name(member).as_deref() == Some("length");
    let writes = member.parent().is_some_and(|parent| match parent.kind() {
        "AssignmentExpression" => {
            let empties = is_length && parent.node("right").is_some_and(|right| facts.source(right) == "0");
            parent.node("left") == Some(member) && !empties
        }
        "UpdateExpression" => true,
        "UnaryExpression" => parent.text("operator").as_deref() == Some("delete"),
        _ => false,
    });
    writes && (is_length || member.flag("computed"))
}

pub fn is_dense(facts: Facts, node: Node) -> bool {
    !Holes { facts, seen: HashSet::new() }.are_made(node) && has_full_elements(facts, node)
}

fn is_literal_list(node: Node) -> bool {
    let value = unwrapped(node);
    value.is("ArrayExpression") && !value.nodes("elements").iter().any(|element| element.is("SpreadElement"))
}

/// A list whose elements are written out in the code, so short that its form does not matter. A list that starts empty
/// is filled later and does not count.
pub fn is_written_out(facts: Facts, node: Node) -> bool {
    let list = unwrapped(node);
    if is_literal_list(list) {
        return true;
    }
    let definition = first_def(facts.scopes, list).filter(|definition| {
        list.is("Identifier") && definition.kind == DefKind::Variable && is_const_declarator(definition.node)
    });
    let init = definition.and_then(|definition| definition.node.node("init")).filter(|init| !is_function(*init));
    init.is_some_and(|init| is_literal_list(init) && !unwrapped(init).list("elements").is_empty())
}
