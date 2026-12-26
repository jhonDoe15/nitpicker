//! Whether a read only asks a question of an object that its holder keeps for good.
use super::calls::Scope;
use super::syntax::{T, accessed_name, declared_type_of, expression, has_modifier, is_wrapper, name_of};
use super::uses::entry_of_node_or_type;
use super::{At, Cx, Found};
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::kind as K;
use serde_json::json;

const EQUALITY: &str = "equals";

fn asks_object(t: T, access: u32) -> bool {
    let mut value = access;
    while let Some(parent) = t.parent(value).filter(|parent| is_wrapper(t.kind(*parent))) {
        value = parent;
    }
    let Some(question) = t.parent(value) else { return false };
    t.kind(question) == K::PROPERTY_ACCESS_EXPRESSION
        && t.child(question, "questionDotToken").is_none()
        && accessed_name(t, question).is_some_and(|name| name != EQUALITY)
        && t.parent(question)
            .is_some_and(|call| t.kind(call) == K::CALL_EXPRESSION && expression(t, call) == Some(question))
}

/// A `readonly` field that holds a project class or interface without an equality of its own, read only to
/// call a method on it. The answer then depends on that object, not on the state of the holder.
pub fn is_asked_collaborator(cx: &mut Cx, scope: &Scope, access: u32) -> Found<bool> {
    let table = cx.table(scope.file);
    let t = &*table;
    if t.kind(access) != K::PROPERTY_ACCESS_EXPRESSION || !asks_object(t, access) {
        return Ok(false);
    }
    let Some(name) = name_of(t, access) else {
        return Ok(false);
    };
    let symbol = cx.symbol(At {
        file: scope.file,
        node: name,
    })?;
    let Some(declaration) = cx.value_declaration(symbol.as_deref())? else {
        return Ok(false);
    };
    let declared = cx.table(declaration.file);
    if !has_modifier(&declared, declaration.node, K::READONLY_KEYWORD) {
        return Ok(false);
    }
    let at = At {
        file: scope.file,
        node: access,
    };
    let type_node = declared_type_of(&declared, declaration.node).map(|node| At {
        file: declaration.file,
        node,
    });
    let entry = entry_of_node_or_type(cx, type_node, |cx| cx.type_at(at))?;
    if !entry.is_some_and(|entry| matches!(cx.registry.entries[entry].kind, "class" | "interface" | "data")) {
        return Ok(false);
    }
    let Some(kind) = cx.type_at(at)? else { return Ok(false) };
    let plain: Option<Type> = cx.session.ask("getNonNullableType", json!({ "objectId": kind.id }))?;
    match plain {
        Some(plain) => Ok(!cx.has_property(&plain, EQUALITY)?),
        None => Ok(false),
    }
}
