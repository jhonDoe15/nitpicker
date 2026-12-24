//! `_NarrowedDeprecatedKeys`: the keys of object literals that are deprecated in some members of the expected
//! union, and in none of the members the literal can be. A linter that looks a key up on the whole union finds
//! the deprecated one and reports it although the object is of another type (`{ type: 'member', computed: true }`
//! where only the `computed` of `{ type: 'enum' }` is deprecated).
mod discriminants;
mod names;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::{kind, object_flags, symbol_flags, type_flags};
use discriminants::{can_be, discriminants_of, givens};
use names::Names;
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

/// Whether an interface or class above the type deprecates the property: a declaration without a comment of its
/// own takes over the one it overrides.
fn inherits_deprecation(types: &mut Types, member: &Type, name: &str) -> bool {
    let own = types.target(member).unwrap_or_else(|| member.clone());
    own.object_flags & object_flags::CLASS_OR_INTERFACE != 0 && types.base_types(&own).iter().any(|base| deprecates(types, base, name) == Some(true))
}

/// Whether the type deprecates the property; `None` when it has none of that name.
fn deprecates(types: &mut Types, member: &Type, name: &str) -> Option<bool> {
    let property = types.property(member, name)?;
    Some(is_deprecated(types, &property) || inherits_deprecation(types, member, name))
}

/// Whether some member of the union deprecates the key. Each member is asked, since the union itself only has the
/// properties that all of its members have.
fn is_deprecated_in_some(types: &mut Types, union: &Type, name: &str) -> bool {
    let question = format!("{RULE} {} {name}", union.id);
    if let Some(known) = types.kept.get(&question) {
        return *known;
    }
    let members = types.parts(union);
    let kinds: Vec<u64> = members.iter().map(|member| member.id).collect();
    let asked = types.session.properties_ahead(&kinds, name);
    types.answered(asked);
    let found = members.iter().any(|member| deprecates(types, member, name) == Some(true));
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
    let answers: Vec<bool> = members.iter().filter_map(|member| deprecates(types, member, name)).collect();
    !answers.is_empty() && !answers.contains(&true)
}

fn has_deprecated_name(names: &Names, literal: Node) -> bool {
    literal.nodes("properties").into_iter().filter_map(key_of).any(|(_, name)| names.has(&name))
}

fn candidates<'v>(types: &mut Types, names: &mut Names, nodes: impl Iterator<Item = Node<'v>>) -> Vec<Candidate<'v>> {
    let mut literals: Vec<Node> = nodes.filter(|node| node.is("ObjectExpression") && node.nodes("properties").len() > 1 && !discriminants_of(*node).is_empty()).collect();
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

/// The start of every key of the literal that only members the literal is not deprecate.
fn narrowed_keys(types: &mut Types, names: &Names, literal: Node, expected: &Type) -> Vec<u32> {
    let Some(union) = types.non_nullable(expected).filter(|union| union.flags & type_flags::UNION != 0) else {
        return Vec::new();
    };
    let mut deprecated = Vec::new();
    for property in literal.nodes("properties") {
        let Some((key, name)) = key_of(property) else { continue };
        if names.has(&name) && is_deprecated_in_some(types, &union, &name) {
            deprecated.push((property, key.start(), name));
        }
    }
    if deprecated.is_empty() {
        return Vec::new();
    }
    let given = givens(types, literal);
    let all = types.parts(&union);
    let members: Vec<Type> = all.iter().filter(|member| can_be(types, member, &given)).cloned().collect();
    if members.len() == all.len() {
        return Vec::new();
    }
    let current = deprecated.into_iter().filter(|(property, _, name)| is_current_in(types, &members, name) && !reads_deprecated_variable(types, *property));
    current.map(|(_, start, _)| start).collect()
}

fn found_in<'v>(types: &mut Types, nodes: impl Iterator<Item = Node<'v>>) -> Vec<u32> {
    let mut names: Names = types.take_store();
    let candidates = candidates(types, &mut names, nodes);
    let questions = candidates.iter().map(|candidate| json!({ "location": candidate.handle })).collect();
    let expected: Result<Vec<Option<Type>>, String> = types.session.ask_many("getContextualType", questions);
    let expected = types.answered(expected);
    let typed = candidates.iter().zip(expected).filter_map(|(candidate, expected)| Some((candidate.literal, expected?)));
    let found = typed.flat_map(|(literal, expected)| narrowed_keys(types, &names, literal, &expected)).collect();
    types.put_store(names);
    found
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
