//! Whether a value can be a React element, judged by its type: a `props` property alone does not make it one.
use super::Analysis;
use super::placement::is_component;
use super::reads::below;
use super::syntax::{text, unwrap_expression};
use super::uses::function_around;
use crate::typescript::types::nodes::{NodeTable, ROOT, parse_handle};
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::kind as K;
use crate::typescript::types::tables::type_flags as F;
use serde_json::json;

/// The members of an element.
const ELEMENT_KEYS: [&str; 5] = ["$$typeof", "key", "props", "ref", "type"];
const OPEN: u32 = F::ANY | F::UNKNOWN | F::INSTANTIABLE;

/// The props object that a component is given, which is never an element.
fn is_own_props(table: &NodeTable, pattern: u32) -> bool {
    let parameter = table
        .parent(pattern)
        .filter(|parent| table.kind(*parent) == K::PARAMETER);
    parameter
        .and_then(|parameter| table.parent(parameter).map(|function| (parameter, function)))
        .is_some_and(|(parameter, function)| {
            table.listed(function, "parameters").first() == Some(&parameter) && is_component(table, function)
        })
}

fn is_assignable(analysis: &mut Analysis, source: &Type, target: &Type) -> Result<bool, String> {
    analysis.session.ask(
        "isTypeAssignableTo",
        json!({ "source": source.id, "target": target.id }),
    )
}

/// The types that a union or an intersection is made of, or the type itself.
fn members_of(analysis: &mut Analysis, kind: Type, group: u32) -> Result<Vec<Type>, String> {
    if kind.flags & group == 0 {
        return Ok(vec![kind]);
    }
    let found: Option<Vec<Type>> = analysis.session.ask("getTypesOfType", json!({ "objectId": kind.id }))?;
    Ok(found.unwrap_or_default())
}

/// Whether a type takes any name, as `Record<string, unknown>` does.
fn is_dictionary(analysis: &mut Analysis, kind: &Type) -> Result<bool, String> {
    if kind.flags & F::OBJECT == 0 || analysis.session.property_of(kind.id, "length")?.is_some() {
        return Ok(false);
    }
    let found: Option<Vec<serde_json::Value>> = analysis
        .session
        .ask("getIndexInfosOfType", json!({ "type": kind.id }))?;
    Ok(found.is_some_and(|found| !found.is_empty()))
}

fn fits(analysis: &mut Analysis, kind: Option<Type>, element: &Type) -> Result<bool, String> {
    let Some(kind) = kind.filter(|kind| kind.flags & OPEN == 0) else {
        return Ok(true);
    };
    let bare: Option<Type> = analysis
        .session
        .ask("getNonNullableType", json!({ "objectId": kind.id }))?;
    let Some(bare) = bare.filter(|bare| bare.flags & OPEN == 0) else {
        return Ok(true);
    };
    for member in members_of(analysis, bare, F::UNION)? {
        // `T & {}` is what is left of a type parameter without null.
        let parts = members_of(analysis, member.clone(), F::INTERSECTION)?;
        if parts.iter().any(|part| part.flags & OPEN != 0)
            || is_dictionary(analysis, &member)?
            || is_assignable(analysis, element, &member)?
            || is_assignable(analysis, &member, element)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The outermost function around a value that does not declare the name it starts with again further in.
fn declaring_function(table: &NodeTable, node: u32) -> u32 {
    let root = std::iter::successors(Some(node), |node| table.child(*node, "expression"))
        .last()
        .unwrap_or(node);
    let name = text(table, root);
    let mut function = function_around(table, node);
    while function != ROOT && !declares(table, function, &name) {
        function = function_around(table, function);
    }
    function
}

fn declares(table: &NodeTable, function: u32, name: &str) -> bool {
    let is_declaration = |node: u32| {
        matches!(
            table.kind(node),
            K::PARAMETER | K::VARIABLE_DECLARATION | K::BINDING_ELEMENT
        ) && function_around(table, node) == function
            && table
                .child(node, "name")
                .is_some_and(|found| text(table, found) == name)
    };
    below(table, function).into_iter().any(is_declaration)
}

/// Whether an access calls a method (`node.map(...)`) or asks for a length, as code does that also takes lists and
/// texts of elements.
fn is_of_list(table: &NodeTable, access: u32) -> bool {
    let call = table
        .parent(access)
        .filter(|parent| table.kind(*parent) == K::CALL_EXPRESSION);
    call.is_some_and(|call| table.child(call, "expression") == Some(access))
        || table
            .child(access, "name")
            .is_some_and(|name| text(table, name) == "length")
}

/// Whether the code around a value without a type also reads members of it that no element has.
fn has_other_members(table: &NodeTable, node: u32) -> bool {
    let is_foreign = |name: Option<u32>| {
        name.is_some_and(|name| {
            let name = text(table, name);
            !ELEMENT_KEYS.contains(&&*name) && !name.starts_with('_')
        })
    };
    if table.kind(node) == K::OBJECT_BINDING_PATTERN {
        let keys = table.listed(node, "elements").into_iter().map(|element| {
            table
                .child(element, "propertyName")
                .or_else(|| table.child(element, "name"))
        });
        return keys.into_iter().any(is_foreign);
    }
    let written = table.node_text(node);
    below(table, declaring_function(table, node)).into_iter().any(|access| {
        table.kind(access) == K::PROPERTY_ACCESS_EXPRESSION
            && table
                .child(access, "expression")
                .is_some_and(|object| table.node_text(object) == written)
            && is_foreign(table.child(access, "name"))
            && !is_of_list(table, access)
    })
}

/// The type an identifier is declared with, before the tests around it narrowed it.
fn declared_type(analysis: &mut Analysis, path: &str, identifier: u32) -> Result<Option<Type>, String> {
    let table = analysis.table(path)?;
    let symbol = analysis.session.symbol_at(&table.handle(identifier, path))?;
    let Some(declaration) = symbol.and_then(|symbol| symbol.value_declaration.clone()) else {
        return Ok(None);
    };
    let Some((node, _, path)) = parse_handle(&declaration) else {
        return Ok(None);
    };
    let table = analysis.table(path)?;
    match table.child(node, "name") {
        Some(name) => analysis.session.type_at(&table.handle(name, path)),
        None => Ok(None),
    }
}

/// Whether the types let the value of `node`, an expression or a pattern that takes it apart, be an element.
pub fn may_be_element(analysis: &mut Analysis, path: &str, node: u32) -> Result<bool, String> {
    let table = analysis.table(path)?;
    let node = unwrap_expression(&table, node);
    let Some(sample) = analysis.registry.outside.sample.clone() else {
        return Ok(true);
    };
    let Some(element) = analysis.session.type_at(&sample)? else {
        return Ok(true);
    };
    let kind = analysis.session.type_at(&table.handle(node, path))?;
    if fits(analysis, kind, &element)? {
        return Ok(true);
    }
    if table.kind(node) != K::IDENTIFIER {
        return Ok(false);
    }
    let declared = declared_type(analysis, path, node)?;
    Ok(declared.is_some_and(|declared| declared.flags & (F::ANY | F::UNKNOWN) != 0))
}

/// Whether the code around a value whose source is not followed shows that it is no element: it takes other members of
/// it, it is a component that takes its props apart, or the type is one for objects with any names.
pub fn is_used_otherwise(analysis: &mut Analysis, path: &str, node: u32) -> Result<bool, String> {
    let table = analysis.table(path)?;
    let node = unwrap_expression(&table, node);
    let kind = analysis.session.type_at(&table.handle(node, path))?;
    let is_open = kind.as_ref().is_none_or(|kind| kind.flags & F::ANY_OR_UNKNOWN != 0);
    let is_dictionary = match &kind {
        Some(kind) => is_dictionary(analysis, kind)?,
        None => false,
    };
    Ok(is_dictionary || is_own_props(&table, node) || (is_open && has_other_members(&table, node)))
}

/// Whether the types let something that these names lead to in the value of `node` be an element.
pub fn may_hold_element(analysis: &mut Analysis, path: &str, node: u32, names: &[String]) -> Result<bool, String> {
    let table = analysis.table(path)?;
    let Some(kind) = analysis.session.type_at(&table.handle(node, path))? else {
        return Ok(true);
    };
    if names.is_empty() {
        // The elements of a list stand for the list where React takes both.
        for member in members_of(analysis, kind, F::UNION)? {
            if analysis.session.property_of(member.id, "forEach")?.is_some() {
                return Ok(true);
            }
        }
        return may_be_element(analysis, path, node);
    }
    let holding = OPEN | F::OBJECT | F::INTERSECTION;
    Ok(members_of(analysis, kind, F::UNION)?
        .iter()
        .any(|member| member.flags & holding != 0))
}
