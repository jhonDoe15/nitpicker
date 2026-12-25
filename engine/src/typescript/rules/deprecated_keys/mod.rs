//! `_NarrowedDeprecatedKeys`: the keys of object literals that are deprecated in some members of the expected
//! union, and not in every member the literal can be. A linter that looks a key up on the whole union finds the
//! deprecated one and reports it although the object is of another type (`{ type: 'member', computed: true }` where
//! only the `computed` of `{ type: 'enum' }` is deprecated), or can be.
mod discriminants;
mod names;
mod tags;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::{kind, symbol_flags};
use discriminants::{can_be, given_by, members_of};
use names::Names;
use serde_json::json;
use std::borrow::Cow;
use tags::{is_deprecated, is_marked};

/// The rule runs only when `--rules` names it: its rows are no problems, they say which reports are wrong.
pub const RULE: &str = "_NarrowedDeprecatedKeys";
const MESSAGE: &str = "not deprecated in every union member this object can be";

/// An object literal with a key that may be deprecated.
struct Candidate<'v> {
    literal: Node<'v>,
    handle: String,
}

fn key_of<'v>(property: Node<'v>) -> Option<(Node<'v>, Cow<'v, str>)> {
    let key = property.node("key").filter(|_| property.is("Property"))?;
    let is_name = key.is("Identifier") && !property.flag("computed");
    let name = if is_name {
        key.name()
    } else {
        key.text("value").or_else(|| key.text("raw"))
    };
    Some((key, name?))
}

/// Where the linter reports a key: `['name']` begins with its bracket.
fn start_of(property: Node, key: Node) -> u32 {
    if property.flag("computed") {
        property.start()
    } else {
        key.start()
    }
}

/// Whether the type deprecates the property; `None` when it has none of that name.
fn deprecates(types: &mut Types, member: &Type, name: &str) -> Option<bool> {
    let property = types.property(member, name)?;
    Some(is_deprecated(types, &property))
}

/// Whether a member of the expected type may deprecate the key. Each member is asked, since a union itself only has
/// the properties that all of its members have.
fn is_marked_in_some(types: &mut Types, expected: &Type, name: &str) -> bool {
    let question = format!("{RULE} {} {name}", expected.id);
    if let Some(known) = types.kept.get(&question) {
        return *known;
    }
    let members = members_of(types, expected);
    let kinds: Vec<u64> = members.iter().map(|member| member.id).collect();
    let asked = types.session.properties_ahead(&kinds, name);
    types.answered(asked);
    let found = members.iter().any(|member| {
        types
            .property(member, name)
            .is_some_and(|property| is_marked(types, &property))
    });
    if types.refused.is_none() {
        types.kept.insert(question, found);
    }
    found
}

/// Whether `{ name }` reads a variable that is deprecated itself, which stays a correct report.
fn reads_deprecated_variable(types: &mut Types, property: Node) -> bool {
    if !property.flag("shorthand") {
        return false;
    }
    let Some(handle) = types.handle_at(
        Some(kind::SHORTHAND_PROPERTY_ASSIGNMENT),
        property.start(),
        property.end(),
    ) else {
        return true;
    };
    let found: Result<Option<Symbol>, String> = types
        .session
        .ask("getShorthandAssignmentValueSymbol", json!({ "location": handle }));
    let Some(variable) = types.answered(found) else {
        return true;
    };
    if is_deprecated(types, &variable) {
        return true;
    }
    if variable.flags & symbol_flags::ALIAS == 0 {
        return false;
    }
    let target = types.session.aliased(&variable);
    types
        .answered(target)
        .is_none_or(|target| is_deprecated(types, &target))
}

/// Whether a member has the key and does not deprecate it.
fn is_current_in(types: &mut Types, members: &[Type], name: &str) -> bool {
    members
        .iter()
        .any(|member| deprecates(types, member, name) == Some(false))
}

fn has_deprecated_name(names: &Names, literal: Node) -> bool {
    literal
        .nodes("properties")
        .into_iter()
        .filter_map(key_of)
        .any(|(_, name)| names.has(&name))
}

fn candidates<'v>(types: &mut Types, names: &mut Names, nodes: impl Iterator<Item = Node<'v>>) -> Vec<Candidate<'v>> {
    let mut literals: Vec<Node> = nodes.filter(|node| node.is("ObjectExpression")).collect();
    if literals.is_empty() {
        return Vec::new();
    }
    names.read(types);
    literals.retain(|literal| has_deprecated_name(names, *literal));
    literals
        .into_iter()
        .filter_map(|literal| {
            let handle = types.handle_at(Some(kind::OBJECT_LITERAL_EXPRESSION), literal.start(), literal.end())?;
            Some(Candidate { literal, handle })
        })
        .collect()
}

/// The start of every key of the literal that some member the literal can be has and does not deprecate. A literal
/// that fits no member, as an asserted one may, can be any.
fn narrowed_keys(types: &mut Types, names: &Names, literal: Node, expected: &Type) -> Vec<u32> {
    let Some(expected) = types.non_nullable(expected) else {
        return Vec::new();
    };
    let mut marked = Vec::new();
    for property in literal.nodes("properties") {
        let Some((key, name)) = key_of(property) else { continue };
        if names.has(&name) && is_marked_in_some(types, &expected, &name) {
            marked.push((property, start_of(property, key), name));
        }
    }
    if marked.is_empty() {
        return Vec::new();
    }
    let given = given_by(types, literal);
    let all = members_of(types, &expected);
    let fitting: Vec<Type> = all
        .iter()
        .filter(|member| can_be(types, member, &given))
        .cloned()
        .collect();
    let members = if fitting.is_empty() { all } else { fitting };
    let current = marked.into_iter().filter(|(property, _, name)| {
        is_current_in(types, &members, name) && !reads_deprecated_variable(types, *property)
    });
    current.map(|(_, start, _)| start).collect()
}

fn found_in<'v>(types: &mut Types, nodes: impl Iterator<Item = Node<'v>>) -> Vec<u32> {
    let mut names: Names = types.take_store();
    let candidates = candidates(types, &mut names, nodes);
    let questions = candidates
        .iter()
        .map(|candidate| json!({ "location": candidate.handle }))
        .collect();
    let expected: Result<Vec<Option<Type>>, String> = types.session.ask_many("getContextualType", questions);
    let expected = types.answered(expected);
    let typed = candidates
        .iter()
        .zip(expected)
        .filter_map(|(candidate, expected)| Some((candidate.literal, expected?)));
    let found = typed
        .flat_map(|(literal, expected)| narrowed_keys(types, &names, literal, &expected))
        .collect();
    types.put_store(names);
    found
}

/// A question without an answer leaves the reports of the file as they are; it does not send the file back.
pub fn check(context: &mut Context) {
    let (Some((view, _)), Some(types)) = (context.estree, context.types) else {
        return;
    };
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
