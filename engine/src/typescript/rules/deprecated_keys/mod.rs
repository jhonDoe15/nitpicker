//! `_NarrowedDeprecatedKeys`: the keys of object literals that are deprecated in some members of the expected
//! union, and in none of the members the literal can be. A linter that looks a key up on the whole union finds
//! the deprecated one and reports it although the object is of another type (`{ type: 'member', computed: true }`
//! where only the `computed` of `{ type: 'enum' }` is deprecated).
mod discriminants;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::{kind, symbol_flags, type_flags};
use discriminants::{Discriminant, can_be, discriminants_of};
use serde::Deserialize;
use serde_json::json;
use std::borrow::Cow;

/// The rule runs only when `--rules` names it: its rows are no problems, they say which reports are wrong.
pub const RULE: &str = "_NarrowedDeprecatedKeys";
const MESSAGE: &str = "deprecated only in union members this object is not";

#[derive(Deserialize)]
struct Tag {
    name: String,
}

/// An object literal with a property that can tell the members of a union apart.
struct Candidate<'v> {
    literal: Node<'v>,
    handle: String,
}

fn key_of<'v>(property: Node<'v>) -> Option<(Node<'v>, Cow<'v, str>)> {
    let key = property.node("key").filter(|_| property.is("Property") && !property.flag("computed"))?;
    let name = if key.is("Identifier") { key.name() } else { key.text("value") };
    Some((key, name?))
}

fn is_deprecated(types: &mut Types, symbol: &Symbol) -> bool {
    let tags: Option<Vec<Tag>> = types.about("getJsDocTags", symbol.id, json!({ "symbol": symbol.id }));
    tags.unwrap_or_default().iter().any(|tag| tag.name == "deprecated")
}

/// Whether some member of the union deprecates the key. The union's property has the declarations of every
/// member, and one declaration for all of them leaves nothing to tell apart.
fn is_deprecated_in_some(types: &mut Types, union: &Type, name: &str) -> bool {
    types.property(union, name).is_some_and(|property| property.declarations.len() > 1 && is_deprecated(types, &property))
}

/// Whether `{ name }` reads a variable that is deprecated itself, which stays a correct report.
fn reads_deprecated_variable(types: &mut Types, property: Node) -> bool {
    if !property.flag("shorthand") {
        return false;
    }
    let Some(handle) = types.handle_at(Some(kind::SHORTHAND_PROPERTY_ASSIGNMENT), property.start(), property.end()) else {
        return true;
    };
    let found: Result<Option<Symbol>, String> = types.session.ask("getShorthandAssignmentValueSymbol", json!({ "location": handle }));
    let Some(variable) = types.answered(found) else { return true };
    if is_deprecated(types, &variable) {
        return true;
    }
    if variable.flags & symbol_flags::ALIAS == 0 {
        return false;
    }
    let target = types.session.aliased(&variable);
    types.answered(target).is_none_or(|target| is_deprecated(types, &target))
}

/// Whether the members the literal can be have the key, and none of them deprecates it.
fn is_current_in(types: &mut Types, members: &[Type], name: &str) -> bool {
    let mut found = false;
    for member in members {
        let Some(property) = types.property(member, name) else { continue };
        if is_deprecated(types, &property) {
            return false;
        }
        found = true;
    }
    found
}

fn candidates<'v>(types: &mut Types, nodes: impl Iterator<Item = Node<'v>>) -> Vec<Candidate<'v>> {
    let literals = nodes.filter(|node| node.is("ObjectExpression") && node.nodes("properties").len() > 1 && !discriminants_of(*node).is_empty());
    literals
        .filter_map(|literal| {
            let handle = types.handle_at(Some(kind::OBJECT_LITERAL_EXPRESSION), literal.start(), literal.end())?;
            Some(Candidate { literal, handle })
        })
        .collect()
}

/// The start of every key of the literal that only members the literal is not deprecate.
fn narrowed_keys(types: &mut Types, literal: Node, expected: &Type) -> Vec<u32> {
    let Some(union) = types.non_nullable(expected).filter(|union| union.flags & type_flags::UNION != 0) else {
        return Vec::new();
    };
    let mut deprecated = Vec::new();
    for property in literal.nodes("properties") {
        let Some((key, name)) = key_of(property) else { continue };
        if is_deprecated_in_some(types, &union, &name) {
            deprecated.push((property, key.start(), name));
        }
    }
    if deprecated.is_empty() {
        return Vec::new();
    }
    let given: Vec<Discriminant> = discriminants_of(literal);
    let all = types.parts(&union);
    let members: Vec<Type> = all.iter().filter(|member| can_be(types, member, &given)).cloned().collect();
    if members.len() == all.len() {
        return Vec::new();
    }
    let current = deprecated.into_iter().filter(|(property, _, name)| is_current_in(types, &members, name) && !reads_deprecated_variable(types, *property));
    current.map(|(_, start, _)| start).collect()
}

fn found_in<'v>(types: &mut Types, nodes: impl Iterator<Item = Node<'v>>) -> Vec<u32> {
    let candidates = candidates(types, nodes);
    let questions = candidates.iter().map(|candidate| json!({ "location": candidate.handle })).collect();
    let expected: Result<Vec<Option<Type>>, String> = types.session.ask_many("getContextualType", questions);
    let expected = types.answered(expected);
    let typed = candidates.iter().zip(expected).filter_map(|(candidate, expected)| Some((candidate.literal, expected?)));
    typed.flat_map(|(literal, expected)| narrowed_keys(types, literal, &expected)).collect()
}

/// A question without an answer leaves the reports of the file as they are; it does not send the file back.
pub fn check(context: &mut Context) {
    let (Some((view, _)), Some(types)) = (context.estree, context.types) else { return };
    let mut types = types.borrow_mut();
    if types.refused.is_some() {
        return;
    }
    let found = found_in(&mut types, view.nodes());
    if types.refused.take().is_some() {
        return;
    }
    drop(types);
    for start in found {
        context.report_at(RULE, start, MESSAGE.to_string());
    }
}
