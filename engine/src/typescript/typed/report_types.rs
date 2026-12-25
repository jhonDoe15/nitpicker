//! Type questions about single lint reports, for reports whose rule cannot see types: whether an async function
//! sits where a Promise-returning function is expected, and whether a test title is a string. A question the
//! compiler cannot answer gets `null`, and the caller keeps the report.
use crate::typescript::rules::typed::types::compiler_path;
use crate::typescript::types::server::{Signature, Symbol, Type};
use crate::typescript::types::session::Session;
use crate::typescript::types::tables::{kind, type_flags};
use serde::Deserialize;
use serde_json::{Value, json};

const FUNCTIONS: &[u32] = &[kind::ARROW_FUNCTION, kind::FUNCTION_EXPRESSION];
const STRINGS: u32 =
    type_flags::STRING | type_flags::STRING_LITERAL | type_flags::TEMPLATE_LITERAL | type_flags::STRING_MAPPING;
const OPEN: u32 = type_flags::ANY | type_flags::UNKNOWN;

#[derive(Deserialize)]
pub struct Question {
    file: String,
    /// UTF-16 offsets of the node, without leading trivia.
    start: u32,
    end: u32,
    ask: String,
    /// For a method of an object literal: its name, the extent being the object's.
    #[serde(default)]
    member: Option<String>,
    /// For a call argument: the call's extent and the argument's index.
    #[serde(default)]
    call: Option<Argument>,
}

#[derive(Deserialize)]
pub struct Argument {
    start: u32,
    end: u32,
    index: usize,
}

#[derive(Deserialize, Default)]
pub struct Input {
    questions: Vec<Question>,
}

fn parts(session: &mut Session, found: Type) -> Result<Vec<Type>, String> {
    if found.flags & type_flags::UNION_OR_INTERSECTION == 0 {
        return Ok(vec![found]);
    }
    let listed: Option<Vec<Type>> = session.ask("getTypesOfType", json!({ "objectId": found.id }))?;
    Ok(listed.unwrap_or_default())
}

fn is_thenable(session: &mut Session, found: Type) -> Result<bool, String> {
    for part in parts(session, found)? {
        let apparent: Option<Type> = session.ask("getApparentType", json!({ "objectId": part.id }))?;
        if let Some(apparent) = apparent
            && session.property_of(apparent.id, "then")?.is_some()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn returns_promise(session: &mut Session, function: Type) -> Result<bool, String> {
    for part in parts(session, function)? {
        let signatures = session.server.signatures_of(&session.project, part.id, false)?;
        for signature in signatures {
            let returned: Option<Type> =
                session.ask("getReturnTypeOfSignature", json!({ "objectId": signature.id }))?;
            if let Some(returned) = returned
                && returned.flags & OPEN == 0
                && is_thenable(session, returned)?
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[derive(Deserialize)]
struct IndexInfo {
    #[serde(rename = "keyType")]
    key: Option<Type>,
    #[serde(rename = "valueType", alias = "type")]
    value: Option<Type>,
}

/// The value type of the type's string index signature, which a property without its own declaration has.
fn string_index(session: &mut Session, holder: &Type) -> Result<Option<Type>, String> {
    let infos: Option<Vec<serde_json::Value>> = session.ask("getIndexInfosOfType", json!({ "type": holder.id }))?;
    let infos = infos
        .unwrap_or_default()
        .into_iter()
        .filter_map(|info| serde_json::from_value::<IndexInfo>(info).ok());
    let by_string = |info: &IndexInfo| info.key.as_ref().is_some_and(|key| key.flags & type_flags::STRING != 0);
    Ok(infos.filter(by_string).find_map(|info| info.value))
}

/// The declared type of the parameter a call argument is passed to, before the call's type arguments are
/// inferred: the inferred one would come from the argument itself.
fn declared_parameter(session: &mut Session, file: &str, argument: &Argument) -> Result<Option<Type>, String> {
    let mut call = None;
    for call_kind in [kind::CALL_EXPRESSION, kind::NEW_EXPRESSION] {
        call = call.or(session.handle(file, Some(call_kind), argument.start, argument.end)?);
    }
    let Some(call) = call else { return Ok(None) };
    let resolved: Option<Signature> = session.ask("getResolvedSignature", json!({ "location": call }))?;
    let Some(declaration) = resolved.and_then(|signature| signature.declaration) else {
        return Ok(None);
    };
    let declared: Option<Signature> = session.ask("getSignatureFromDeclaration", json!({ "location": declaration }))?;
    let Some(declared) = declared else { return Ok(None) };
    let parameters: Option<Vec<Symbol>> =
        session.ask("getParametersOfSignature", json!({ "objectId": declared.id }))?;
    let Some(parameter) = parameters.unwrap_or_default().into_iter().nth(argument.index) else {
        return Ok(None);
    };
    session
        .server
        .type_of_symbol_at(&session.project, parameter.id, &declaration)
}

/// The type the function's position expects: the declared parameter type for a call argument, otherwise its
/// contextual type; for a method of an object literal, the type of that property in it.
fn expected_function(
    session: &mut Session,
    file: &str,
    handle: &str,
    question: &Question,
) -> Result<Option<Type>, String> {
    let slot: Option<Type> = match &question.call {
        Some(argument) => declared_parameter(session, file, argument)?,
        None => session.ask("getContextualType", json!({ "location": handle }))?,
    };
    let (Some(slot), Some(member)) = (slot.clone(), question.member.as_deref()) else {
        return Ok(slot);
    };
    for part in parts(session, slot)? {
        let found = match session.property_of(part.id, member)? {
            Some(property) => session
                .server
                .type_of_symbol_at(&session.project, property.id, handle)?,
            None => string_index(session, &part)?,
        };
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}

/// Whether the function sits where a function returning a thenable is expected.
fn expects_promise(session: &mut Session, file: &str, handle: &str, question: &Question) -> Result<bool, String> {
    match expected_function(session, file, handle, question)? {
        Some(function) => returns_promise(session, function),
        None => Ok(false),
    }
}

/// Whether the expression is a string, or of a type that may hold one (`any`, `unknown`).
fn may_be_string(session: &mut Session, handle: &str) -> Result<bool, String> {
    let Some(found) = session.type_at(handle)? else {
        return Ok(true);
    };
    if found.flags & OPEN != 0 {
        return Ok(true);
    }
    let intersection = found.flags & type_flags::INTERSECTION != 0;
    let listed = parts(session, found)?;
    let strings = |part: &Type| part.flags & STRINGS != 0;
    Ok(if intersection {
        listed.iter().any(strings)
    } else {
        listed.iter().all(strings)
    })
}

fn handle_of(session: &mut Session, file: &str, question: &Question) -> Result<Option<String>, String> {
    if question.ask == "promise-context" && question.member.is_none() {
        for &function in FUNCTIONS {
            if let Some(handle) = session.handle(file, Some(function), question.start, question.end)? {
                return Ok(Some(handle));
            }
        }
        return Ok(None);
    }
    session.handle(file, None, question.start, question.end)
}

fn answer(session: &mut Session, question: &Question) -> Result<Option<bool>, String> {
    let file = compiler_path(&question.file);
    if !session.files.contains(&file) {
        return Ok(None);
    }
    let Some(handle) = handle_of(session, &file, question)? else {
        return Ok(None);
    };
    match question.ask.as_str() {
        "promise-context" => expects_promise(session, &file, &handle, question).map(Some),
        "string-type" => may_be_string(session, &handle).map(Some),
        other => Err(format!("unknown report-types question {other}")),
    }
}

/// One answer per question, in order; `null` where the compiler gave none.
pub fn check(session: &mut Session, input: &Input) -> Value {
    let answers: Vec<Value> = input
        .questions
        .iter()
        .map(|question| match answer(session, question) {
            Ok(Some(found)) => json!(found),
            Ok(None) | Err(_) => Value::Null,
        })
        .collect();
    json!({ "answers": answers })
}
