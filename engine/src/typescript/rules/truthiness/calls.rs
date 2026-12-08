//! What the rule asks about a call: the argument an assertion function asserts is truthy
//! (`findTruthinessAssertedArgument`), and whether it is an array method that takes a predicate
//! (`isArrayMethodCallWithPredicate`).
use super::variants::{constituents, intersection_constituents};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::kind;
use serde::Deserialize;
use serde_json::json;

const PREDICATE_METHODS: &[&str] = &["every", "filter", "find", "findIndex", "findLast", "findLastIndex", "some"];
const ASSERTS_IDENTIFIER: u32 = 3;

#[derive(Deserialize, Default)]
struct Predicate {
    kind: u32,
    #[serde(default, rename = "parameterIndex")]
    parameter_index: Option<i64>,
    #[serde(default, rename = "type")]
    kind_type: Option<serde_json::Value>,
}

fn checkable_arguments(call: Node) -> Vec<Node> {
    call.nodes("arguments").into_iter().take_while(|argument| !argument.is("SpreadElement")).collect()
}

fn type_predicate(types: &mut Types, call: Node) -> Option<Predicate> {
    let handle = types.handle_at(Some(kind::CALL_EXPRESSION), call.start(), call.end())?;
    let signature: Result<Option<crate::typescript::types::server::Signature>, String> =
        types.session.ask("getResolvedSignature", json!({ "location": handle }));
    let signature = types.answered(signature)?;
    let found: Result<Option<Predicate>, String> = types.session.ask("getTypePredicateOfSignature", json!({ "signature": signature.id }));
    types.answered(found)
}

/// `findTruthinessAssertedArgument`.
pub fn asserted_argument<'v>(types: &mut Types, call: Node<'v>) -> Option<Node<'v>> {
    let arguments = checkable_arguments(call);
    if arguments.is_empty() {
        return None;
    }
    let predicate = type_predicate(types, call)?;
    if predicate.kind != ASSERTS_IDENTIFIER || predicate.kind_type.as_ref().is_some_and(|found| !found.is_null()) {
        return None;
    }
    let index = predicate.parameter_index?;
    let at = if index < 0 { arguments.len() as i64 + index } else { index };
    usize::try_from(at).ok().and_then(|at| arguments.get(at).copied())
}

fn literal_text(node: Node) -> Option<String> {
    if node.is("Literal") {
        return match node.get("value") {
            Value::Text(..) => node.text("value").map(|text| text.into_owned()),
            Value::Number(number) => Some(number_text(number)),
            Value::Bool(flag) => Some(flag.to_string()),
            Value::Null if node.text("raw").as_deref() == Some("null") => Some("null".to_string()),
            _ => None,
        };
    }
    let quasis = node.nodes("quasis");
    if node.is("TemplateLiteral") && quasis.len() == 1 && node.nodes("expressions").is_empty() {
        return quasis[0].node("value").and_then(|value| value.text("cooked")).map(|text| text.into_owned());
    }
    None
}

fn number_text(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e21 { format!("{}", number as i64) } else { number.to_string() }
}

fn constant_text(scopes: &Scopes, identifier: Node) -> Option<String> {
    let symbol = scopes.variable_named(identifier)?;
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else { return None };
    let declaration = definition.node.parent()?;
    let constant = definition.kind == DefKind::Variable && declaration.text("kind").as_deref() == Some("const");
    if !constant || definition.node.node("id") != Some(definition.name) {
        return None;
    }
    literal_text(definition.node.node("init")?)
}

/// `getStaticMemberAccessValue` for the property forms a call to an array method takes.
fn member_name(scopes: &Scopes, member: Node) -> Option<String> {
    let property = member.node("property")?;
    if !member.flag("computed") && (property.is("Identifier") || property.is("PrivateIdentifier")) {
        return property.name().map(|name| name.into_owned());
    }
    if property.is("Identifier") {
        return constant_text(scopes, property);
    }
    literal_text(property)
}

fn constrained_type(types: &mut Types, node: Node) -> Option<Type> {
    let found = types.type_at(node.start(), node.end())?;
    Some(types.base_constraint(&found).unwrap_or(found))
}

/// `isArrayMethodCallWithPredicate`.
pub fn is_predicate_method_call(types: &mut Types, scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else { return false };
    if !member_name(scopes, callee).is_some_and(|name| PREDICATE_METHODS.contains(&name.as_str())) {
        return false;
    }
    let Some(object) = callee.node("object") else { return false };
    let Some(found) = constrained_type(types, object) else { return false };
    let parts: Vec<Type> = constituents(types, &found).iter().flat_map(|part| intersection_constituents(types, part)).collect();
    parts.iter().any(|part| types.is_array_type(part) || types.is_tuple_type(part))
}

/// The return types of a predicate's call signatures, a type parameter replaced by its constraint, as union members.
pub fn predicate_return_parts(types: &mut Types, predicate: Node) -> Vec<Type> {
    let Some(found) = types.type_at(predicate.start(), predicate.end()) else { return Vec::new() };
    let mut parts: Vec<Type> = Vec::new();
    for signature in types.call_signatures(&found) {
        let Some(returned) = types.return_type(&signature) else { continue };
        let returned = if returned.flags & crate::typescript::types::tables::type_flags::TYPE_PARAMETER != 0 {
            types.base_constraint(&returned).unwrap_or(returned)
        } else {
            returned
        };
        for part in constituents(types, &returned) {
            if !parts.iter().any(|kept| kept.id == part.id) {
                parts.push(part);
            }
        }
    }
    parts
}

pub fn constrained(types: &mut Types, node: Node) -> Option<Type> {
    constrained_type(types, node)
}
