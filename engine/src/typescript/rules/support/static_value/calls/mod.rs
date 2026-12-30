//! What `getStaticValue` of eslint-utils evaluates beyond plain values: the string and array methods it allows to
//! be called, `String.fromCharCode`, `String.fromCodePoint`, ``String.raw`...` `` and the `RegExp` getters. Where it
//! would find a value that the engine does not, the evaluation is marked unsure, for a caller that must know.
mod built;
mod methods;

use super::coerce::{primitive, string_of};
use super::{Found, Js, elements, evaluate, property_key};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
pub(super) use built::pairs;
use methods::{array_method, from_char_code, from_code_point, string_method};
use std::borrow::Cow;
use std::cell::Cell;

thread_local! {
    static UNSURE: Cell<bool> = const { Cell::new(false) };
}

/// Whether an evaluation since the last call gave up where eslint-utils would have found a value; resets the mark.
pub fn take_unsure() -> bool {
    UNSURE.with(|unsure| unsure.replace(false))
}

/// Marks the evaluation unsure, for a rule that meets a case its JS original cannot finish.
pub fn mark_unsure() {
    UNSURE.with(|unsure| unsure.set(true));
}

/// No value, marked unsure.
pub(in crate::typescript::rules::support::static_value) fn unsure<T>() -> Option<T> {
    UNSURE.with(|unsure| unsure.set(true));
    None
}

pub(super) const STRING_RANGE: usize = 1 << 20;

/// Two texts in a row; no value, marked unsure, past `STRING_RANGE`, so constants that double each other end.
pub fn joined(left: String, right: &str) -> Option<String> {
    if left.len() + right.len() > STRING_RANGE {
        return unsure();
    }
    Some(left + right)
}

const CALLABLE: [&str; 14] = [
    "BigInt",
    "Date",
    "Object",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "escape",
    "isFinite",
    "isNaN",
    "isPrototypeOf",
    "parseFloat",
    "parseInt",
    "unescape",
];

fn callable_member(name: &str, member: &str) -> bool {
    match name {
        "Math" => member != "random",
        "Array" => matches!(member, "isArray" | "of"),
        "Date" => member == "parse",
        "Number" => matches!(member, "isFinite" | "isNaN" | "parseFloat" | "parseInt"),
        "Object" => matches!(
            member,
            "entries"
                | "is"
                | "isExtensible"
                | "isFrozen"
                | "isSealed"
                | "keys"
                | "values"
                | "freeze"
                | "preventExtensions"
                | "seal"
        ),
        "String" => matches!(member, "fromCharCode" | "fromCodePoint" | "raw"),
        "Symbol" => matches!(member, "for" | "keyFor"),
        _ => false,
    }
}

/// A built-in global the engine has no value for: unsure where eslint-utils would go on to a value, by how the
/// expression around it uses it; a call of a method it does not allow, such as `Math.random()`, has none there either.
pub(super) fn builtin(node: Node, name: &str) -> Option<Js> {
    let Some(parent) = node.parent() else { return unsure() };
    let callee = |call: Node, of: Node| {
        matches!(call.kind(), "CallExpression" | "NewExpression") && call.node("callee") == Some(of)
    };
    if callee(parent, node) {
        return if CALLABLE.contains(&name) { unsure() } else { None };
    }
    let member = parent.is("MemberExpression") && parent.node("object") == Some(node) && !parent.flag("computed");
    let called = parent
        .parent()
        .filter(|call| call.is("CallExpression") && callee(*call, parent));
    match (member, called) {
        (true, Some(_)) => {
            let key = parent.node("property").and_then(|property| property.name());
            if key.is_some_and(|key| callable_member(name, &key)) {
                unsure()
            } else {
                None
            }
        }
        _ => unsure(),
    }
}

/// `new` of a built-in and tagged templates.
pub(super) fn other(scopes: &Scopes, node: Node, depth: usize) -> Option<Found> {
    match node.kind() {
        "NewExpression" => {
            let arguments = elements(
                scopes,
                &node.nodes("arguments").into_iter().map(Some).collect::<Vec<_>>(),
                depth,
            )?;
            let built = match evaluate(scopes, node.node("callee")?, depth + 1)?.0 {
                Js::Function("RegExp") => built::regexp(&arguments),
                Js::Function("Set") => built::set(&arguments),
                Js::Function("Map") => built::map(&arguments),
                _ => unsure(),
            };
            built.map(|built| (built, false))
        }
        "TaggedTemplateExpression" => {
            let (tag, _) = evaluate(scopes, node.node("tag")?, depth + 1)?;
            let quasi = node.node("quasi")?;
            let expressions = elements(
                scopes,
                &quasi.nodes("expressions").into_iter().map(Some).collect::<Vec<_>>(),
                depth,
            )?;
            if tag != Js::Function("raw") {
                return None;
            }
            let raw = |part: Node| match part.get("value") {
                Value::Node(at) => node.view.at(at).text("raw").map(Cow::into_owned),
                _ => None,
            };
            let quasis = quasi.nodes("quasis");
            let mut text = String::new();
            for (index, part) in quasis.iter().enumerate() {
                text.push_str(&raw(*part)?);
                if let Some(expression) = expressions.get(index).filter(|_| index + 1 < quasis.len()) {
                    text.push_str(&string_of(&primitive(expression)?)?);
                }
            }
            Some((Js::Str(text), false))
        }
        _ => None,
    }
}

/// A property `property_of` has no value for: the `String` functions, the `RegExp` getters, else unsure.
pub(super) fn property(object: &Js, key: &str) -> Option<Js> {
    match (object, key) {
        (Js::Function("String"), "fromCharCode" | "fromCodePoint" | "raw") => Some(Js::Function(
            ["fromCharCode", "fromCodePoint", "raw"]
                .into_iter()
                .find(|name| *name == key)?,
        )),
        (Js::Set(items), "size") => Some(Js::Num(items.len() as f64)),
        (Js::Map(entries), "size") => Some(Js::Num(entries.len() as f64)),
        (Js::Regex(raw), _) => {
            let (source, flags) = raw.strip_prefix('/')?.rsplit_once('/')?;
            let flag = |letter: char| Some(Js::Bool(flags.contains(letter)));
            match key {
                "source" => Some(Js::Str(source.to_string())),
                "flags" => Some(Js::Str(
                    "dgimsuvy".chars().filter(|letter| flags.contains(*letter)).collect(),
                )),
                "dotAll" => flag('s'),
                "global" => flag('g'),
                "hasIndices" => flag('d'),
                "ignoreCase" => flag('i'),
                "multiline" => flag('m'),
                "sticky" => flag('y'),
                "unicode" => flag('u'),
                _ => unsure(),
            }
        }
        _ => unsure(),
    }
}

/// `RegExp(pattern, flags)`, which gives what `new RegExp` does.
pub(super) fn regexp(arguments: &[Js]) -> Option<Js> {
    built::regexp(arguments)
}

/// `receiver.method(...arguments)`, where eslint-utils allows the call.
pub(super) fn method(scopes: &Scopes, node: Node, callee: Node, arguments: &[Js], depth: usize) -> Option<Found> {
    let property = callee.node("property")?;
    if property.is("PrivateIdentifier") {
        return None;
    }
    let (object, optional) = evaluate(scopes, callee.node("object")?, depth + 1)?;
    if object.is_nullish() && (optional || node.flag("optional")) {
        return Some((Js::Undefined, true));
    }
    let name = property_key(scopes, callee, property, depth)?;
    let found = match &object {
        Js::Str(text) => string_method(text, &name, arguments),
        Js::Array(items) => array_method(items, &name, arguments),
        Js::Function("String") if name == "fromCharCode" => from_char_code(arguments),
        Js::Function("String") if name == "fromCodePoint" => from_code_point(arguments),
        Js::Set(items) if matches!(name.as_str(), "keys" | "values") => Some(Js::Iterator(items.clone())),
        Js::Map(entries) => match name.as_str() {
            "keys" => Some(Js::Iterator(entries.iter().map(|(key, _)| key.clone()).collect())),
            "values" => Some(Js::Iterator(entries.iter().map(|(_, value)| value.clone()).collect())),
            "entries" => Some(Js::Iterator(pairs(entries.clone()).collect())),
            _ => unsure(),
        },
        Js::Function("String" | "Number") | Js::Num(_) | Js::Object(_) | Js::Set(_) | Js::Iterator(_) => unsure(),
        _ if name == "isPrototypeOf" => unsure(),
        _ => None,
    };
    found.map(|found| (found, false))
}
