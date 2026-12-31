//! `getStaticValue` of `@eslint-community/eslint-utils`: the value an expression has whatever runs, found from
//! literals, operators, templates, the calls eslint-utils allows and the constants they name. The values are the
//! primitives, arrays, sets, maps and plain objects built from them, regular expressions and the `String`, `Number`,
//! `Boolean`, `RegExp`, `Set` and `Map` functions; an expression whose value is anything else, such as another global
//! object, has no static value here.
pub mod calls;
pub mod coerce;
mod size;
#[cfg(test)]
mod tests;

use super::scope::{DefKind, Scopes};
use super::view::{Node, Value};
use crate::typescript::rules::runtime::globals::is_built_in_value;
use coerce::{int32, loosely_equal, number_of, primitive, strictly_equal, truthy};
pub(crate) use coerce::{less_than, string_of, type_of};
use size::{Room, bounded};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq)]
pub enum Js {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Array(Vec<Js>),
    Object(Vec<(String, Js)>),
    Function(&'static str),
    /// A regular expression object, by the text `String` gives it.
    Regex(String),
    /// A `Set` of primitives, in order.
    Set(Vec<Js>),
    /// A `Map` with primitive keys, in order.
    Map(Vec<(Js, Js)>),
    /// What `keys`, `values` or `entries` of a `Set` or `Map` gives.
    Iterator(Vec<Js>),
}

impl Js {
    pub fn is_nullish(&self) -> bool {
        matches!(self, Js::Undefined | Js::Null)
    }
}

const MAX_DEPTH: usize = 64;
const MUTATING_METHODS: [&str; 9] = [
    "copyWithin",
    "fill",
    "pop",
    "push",
    "reverse",
    "shift",
    "sort",
    "splice",
    "unshift",
];
const WRAPPERS: [&str; 6] = [
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "TSNonNullExpression",
    "TSInstantiationExpression",
    "ExpressionStatement",
];

/// `getStaticValue(node, scope)?.value`, `None` when the expression has no static value.
pub fn static_value(scopes: &Scopes, node: Node) -> Option<Js> {
    evaluate(scopes, node, 0).map(|found| found.0)
}

/// `String(getStaticValue(node, scope).value)`, as `getStaticMemberAccessValue` gives a computed key.
pub fn static_string(scopes: &Scopes, node: Node) -> Option<String> {
    string_of(&static_value(scopes, node)?)
}

/// A value, and whether an optional chain cut it short.
type Found = (Js, bool);

fn evaluate(scopes: &Scopes, node: Node, depth: usize) -> Option<Found> {
    let (value, optional) = evaluate_node(scopes, node, depth)?;
    bounded(value, optional)
}

fn evaluate_node(scopes: &Scopes, node: Node, depth: usize) -> Option<Found> {
    if depth > MAX_DEPTH {
        return calls::unsure();
    }
    let next = |child: Option<Node>| child.and_then(|child| evaluate(scopes, child, depth + 1));
    let value = |child: Option<Node>| next(child).map(|found| found.0);
    let plain = |js: Js| Some((js, false));
    match node.kind() {
        kind if WRAPPERS.contains(&kind) => next(node.node("expression")),
        "ChainExpression" => plain(value(node.node("expression"))?),
        "Literal" => plain(literal(node)?),
        "TemplateLiteral" => plain(template(scopes, node, depth)?),
        "Identifier" => plain(identifier(scopes, node, depth)?),
        "ArrayExpression" => plain(Js::Array(elements(scopes, &node.list("elements"), depth)?)),
        "ObjectExpression" => plain(object(scopes, node, depth)?),
        "AssignmentExpression" if node.text("operator").as_deref() == Some("=") => next(node.node("right")),
        "SequenceExpression" => next(node.nodes("expressions").last().copied()),
        "ConditionalExpression" => {
            let test = value(node.node("test"))?;
            next(if truthy(&test) {
                node.node("consequent")
            } else {
                node.node("alternate")
            })
        }
        "LogicalExpression" => logical(node, next),
        "UnaryExpression" => plain(unary(node, value)?),
        "BinaryExpression" => {
            let (left, right) = (value(node.node("left"))?, value(node.node("right"))?);
            plain(binary(&node.text("operator")?, &left, &right).or_else(calls::unsure)?)
        }
        "MemberExpression" => member(scopes, node, depth),
        "CallExpression" => call(scopes, node, depth),
        _ => calls::other(scopes, node, depth),
    }
}

fn literal(node: Node) -> Option<Js> {
    if node.has("regex") {
        return if node.is_null_value() {
            None
        } else {
            node.text("raw").map(|raw| Js::Regex(raw.into_owned()))
        };
    }
    if node.has("bigint") {
        return calls::unsure();
    }
    Some(match node.get("value") {
        Value::Null => Js::Null,
        Value::Bool(flag) => Js::Bool(flag),
        Value::Number(number) => Js::Num(number),
        value @ Value::Text(..) => {
            let units = node.view.utf16(value).or_else(calls::unsure)?;
            Js::Str(String::from_utf16(&units).ok().or_else(calls::unsure)?)
        }
        _ => return None,
    })
}

fn template(scopes: &Scopes, node: Node, depth: usize) -> Option<Js> {
    let expressions = elements(
        scopes,
        &node.nodes("expressions").into_iter().map(Some).collect::<Vec<_>>(),
        depth,
    )?;
    let quasis = node.nodes("quasis");
    let halves = quasis.iter().any(|quasi| match quasi.get("value") {
        Value::Node(at) => node
            .view
            .utf16(node.view.at(at).get("cooked"))
            .is_some_and(|units| String::from_utf16(&units).is_err()),
        _ => false,
    });
    if halves {
        return calls::unsure();
    }
    let cooked = |index: usize| match quasis.get(index).map(|quasi| quasi.get("value")) {
        Some(Value::Node(at)) => node.view.at(at).text("cooked"),
        _ => None,
    };
    let mut text = cooked(0).map_or_else(|| "undefined".to_string(), Cow::into_owned);
    for (index, expression) in expressions.iter().enumerate() {
        text = calls::joined(text, &string_of(&primitive(expression)?)?)?;
        text = calls::joined(
            text,
            &cooked(index + 1).map_or_else(|| "undefined".to_string(), Cow::into_owned),
        )?;
    }
    Some(Js::Str(text))
}

fn elements(scopes: &Scopes, items: &[Option<Node>], depth: usize) -> Option<Vec<Js>> {
    let mut found = Vec::new();
    let mut room = Room::new();
    for item in items {
        let gathered = found.len();
        match item {
            None => found.push(Js::Undefined),
            Some(spread) if spread.is("SpreadElement") => {
                match evaluate(scopes, spread.node("argument")?, depth + 1)?.0 {
                    Js::Array(inner) | Js::Set(inner) | Js::Iterator(inner) => found.extend(inner),
                    Js::Map(entries) => found.extend(calls::pairs(entries)),
                    Js::Str(text) => found.extend(text.chars().map(|character| Js::Str(character.to_string()))),
                    _ => return None,
                }
            }
            Some(item) => found.push(evaluate(scopes, *item, depth + 1)?.0),
        }
        found[gathered..].iter().try_for_each(|value| room.take(value))?;
    }
    Some(found)
}

fn property_key(scopes: &Scopes, owner: Node, key: Node, depth: usize) -> Option<String> {
    if owner.flag("computed") {
        return string_of(&primitive(&evaluate(scopes, key, depth + 1)?.0)?);
    }
    if key.is("Identifier") {
        return key.name().map(Cow::into_owned);
    }
    if key.has("bigint") {
        return key.text("bigint").map(Cow::into_owned);
    }
    key.is("Literal")
        .then(|| literal(key).and_then(|value| string_of(&value)))
        .flatten()
}

fn object(scopes: &Scopes, node: Node, depth: usize) -> Option<Js> {
    let mut fields: Vec<(String, Js)> = Vec::new();
    let set = |fields: &mut Vec<(String, Js)>, key: String, value: Js| match fields
        .iter_mut()
        .find(|(known, _)| *known == key)
    {
        Some(field) => field.1 = value,
        None => fields.push((key, value)),
    };
    let mut room = Room::new();
    for property in node.nodes("properties") {
        if property.is("SpreadElement") {
            match evaluate(scopes, property.node("argument")?, depth + 1)?.0 {
                Js::Object(spread) => {
                    for (key, value) in spread {
                        room.take(&value)?;
                        set(&mut fields, key, value);
                    }
                }
                Js::Undefined | Js::Null | Js::Bool(_) | Js::Num(_) => {}
                _ => return calls::unsure(),
            }
            continue;
        }
        if !property.is("Property") || property.text("kind").as_deref() != Some("init") {
            return None;
        }
        let key = property_key(scopes, property, property.node("key")?, depth)?;
        if key == "__proto__" {
            return calls::unsure();
        }
        let value = evaluate(scopes, property.node("value")?, depth + 1)?.0;
        room.take(&value)?;
        set(&mut fields, key, value);
    }
    Some(Js::Object(fields))
}

fn logical(node: Node, next: impl Fn(Option<Node>) -> Option<Found>) -> Option<Found> {
    let left = next(node.node("left"))?;
    let short = match node.text("operator").as_deref() {
        Some("||") => truthy(&left.0),
        Some("&&") => !truthy(&left.0),
        Some("??") => !left.0.is_nullish(),
        _ => return None,
    };
    if short { Some(left) } else { next(node.node("right")) }
}

fn unary(node: Node, value: impl Fn(Option<Node>) -> Option<Js>) -> Option<Js> {
    let operator = node.text("operator")?;
    if operator == "void" {
        return Some(Js::Undefined);
    }
    let argument = value(node.node("argument"))?;
    Some(match operator.as_ref() {
        "-" => Js::Num(-number_of(&argument)?),
        "+" => Js::Num(number_of(&argument)?),
        "!" => Js::Bool(!truthy(&argument)),
        "~" => Js::Num(f64::from(!int32(number_of(&argument)?))),
        "typeof" => Js::Str(type_of(&argument).to_string()),
        _ => return None,
    })
}

fn binary(operator: &str, left: &Js, right: &Js) -> Option<Js> {
    let numbers = || Some((number_of(left)?, number_of(right)?));
    let shift = |number: f64| (int32(number) as u32) & 31;
    Some(match operator {
        "==" => Js::Bool(loosely_equal(left, right)?),
        "!=" => Js::Bool(!loosely_equal(left, right)?),
        "===" => Js::Bool(strictly_equal(left, right)?),
        "!==" => Js::Bool(!strictly_equal(left, right)?),
        "<" => Js::Bool(less_than(left, right)? == Some(true)),
        ">" => Js::Bool(less_than(right, left)? == Some(true)),
        "<=" => Js::Bool(less_than(right, left)? == Some(false)),
        ">=" => Js::Bool(less_than(left, right)? == Some(false)),
        "+" => {
            let (left, right) = (primitive(left)?, primitive(right)?);
            if matches!(left, Js::Str(_)) || matches!(right, Js::Str(_)) {
                Js::Str(calls::joined(string_of(&left)?, &string_of(&right)?)?)
            } else {
                Js::Num(number_of(&left)? + number_of(&right)?)
            }
        }
        "-" => numbers().map(|(one, other)| Js::Num(one - other))?,
        "*" => numbers().map(|(one, other)| Js::Num(one * other))?,
        "/" => numbers().map(|(one, other)| Js::Num(one / other))?,
        "%" => numbers().map(|(one, other)| Js::Num(one % other))?,
        "**" => numbers().map(|(one, other)| {
            Js::Num(if other.is_nan() || (one.abs() == 1.0 && other.is_infinite()) {
                f64::NAN
            } else {
                one.powf(other)
            })
        })?,
        "|" => numbers().map(|(one, other)| Js::Num(f64::from(int32(one) | int32(other))))?,
        "&" => numbers().map(|(one, other)| Js::Num(f64::from(int32(one) & int32(other))))?,
        "^" => numbers().map(|(one, other)| Js::Num(f64::from(int32(one) ^ int32(other))))?,
        "<<" => numbers().map(|(one, other)| Js::Num(f64::from(int32(one).wrapping_shl(shift(other)))))?,
        ">>" => numbers().map(|(one, other)| Js::Num(f64::from(int32(one).wrapping_shr(shift(other)))))?,
        ">>>" => numbers().map(|(one, other)| Js::Num(f64::from((int32(one) as u32).wrapping_shr(shift(other)))))?,
        _ => return None,
    })
}

fn member(scopes: &Scopes, node: Node, depth: usize) -> Option<Found> {
    let property = node.node("property")?;
    if property.is("PrivateIdentifier") {
        return None;
    }
    let (object, optional) = evaluate(scopes, node.node("object")?, depth + 1)?;
    if object.is_nullish() && (optional || node.flag("optional")) {
        return Some((Js::Undefined, true));
    }
    let key = property_key(scopes, node, property, depth)?;
    Some((
        property_of(&object, &key).or_else(|| calls::property(&object, &key))?,
        false,
    ))
}

fn property_of(object: &Js, key: &str) -> Option<Js> {
    let index = || key.parse::<usize>().ok().filter(|index| index.to_string() == key);
    match object {
        Js::Str(text) if key == "length" => Some(Js::Num(text.encode_utf16().count() as f64)),
        Js::Str(text) => index().and_then(|index| {
            let units: Vec<u16> = text.encode_utf16().collect();
            units
                .get(index)
                .and_then(|unit| String::from_utf16(&[*unit]).ok())
                .map(Js::Str)
        }),
        Js::Array(items) if key == "length" => Some(Js::Num(items.len() as f64)),
        Js::Array(items) => index().map(|index| items.get(index).cloned().unwrap_or(Js::Undefined)),
        Js::Object(fields) => match fields.iter().find(|(name, _)| name == key) {
            Some((_, value)) => Some(value.clone()),
            None if matches!(
                key,
                "constructor" | "toString" | "valueOf" | "hasOwnProperty" | "__proto__"
            ) =>
            {
                None
            }
            None => Some(Js::Undefined),
        },
        _ => None,
    }
}

fn call(scopes: &Scopes, node: Node, depth: usize) -> Option<Found> {
    let arguments = elements(
        scopes,
        &node.nodes("arguments").into_iter().map(Some).collect::<Vec<_>>(),
        depth,
    )?;
    let callee = node.node("callee")?;
    if callee.is("MemberExpression") {
        return calls::method(scopes, node, callee, &arguments, depth);
    }
    let (function, _) = evaluate(scopes, callee, depth + 1)?;
    if function.is_nullish() && node.flag("optional") {
        return Some((Js::Undefined, true));
    }
    let first = arguments.first();
    let found = match function {
        Js::Function("String") => Js::Str(first.map_or(Some(String::new()), |value| string_of(&primitive(value)?))?),
        Js::Function("Number") => Js::Num(first.map_or(Some(0.0), number_of)?),
        Js::Function("Boolean") => Js::Bool(first.is_some_and(truthy)),
        Js::Function("RegExp") => calls::regexp(&arguments)?,
        Js::Function("Set" | "Map") => return None,
        _ => return calls::unsure(),
    };
    Some((found, false))
}

fn identifier(scopes: &Scopes, node: Node, depth: usize) -> Option<Js> {
    let name = node.name()?;
    let Some(symbol) = scopes.variable_named(node) else {
        if !is_built_in_value(&name) {
            return None;
        }
        return match name.as_ref() {
            "undefined" => Some(Js::Undefined),
            "NaN" => Some(Js::Num(f64::NAN)),
            "Infinity" => Some(Js::Num(f64::INFINITY)),
            "String" => Some(Js::Function("String")),
            "Number" => Some(Js::Function("Number")),
            "Boolean" => Some(Js::Function("Boolean")),
            "RegExp" => Some(Js::Function("RegExp")),
            "Set" => Some(Js::Function("Set")),
            "Map" => Some(Js::Function("Map")),
            other => calls::builtin(node, other),
        };
    };
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let declaration = definition.node.parent()?;
    let constant =
        declaration.text("kind").as_deref() == Some("const") || effectively_constant(scopes, symbol, definition.name);
    if definition.kind != DefKind::Variable
        || !constant
        || !definition.node.node("id").is_some_and(|id| id.is("Identifier"))
    {
        return None;
    }
    let init = definition.node.node("init")?;
    scopes.evaluated.value(symbol, (symbol, depth), || {
        let found = evaluate(scopes, init, depth + 1)?.0;
        (!matches!(
            found,
            Js::Array(_) | Js::Object(_) | Js::Regex(_) | Js::Set(_) | Js::Map(_) | Js::Iterator(_)
        ) || !mutated_in_property(scopes, symbol, depth))
        .then_some(found)
    })
}

/// `isEffectivelyConst`: one initializing write and only reads besides it.
fn effectively_constant(scopes: &Scopes, symbol: oxc_semantic::SymbolId, name: Node) -> bool {
    let references = scopes.references(symbol);
    let inits = references
        .iter()
        .filter(|reference| reference.write && reference.identifier == name)
        .count();
    let reads = references
        .iter()
        .filter(|reference| reference.read && !reference.write)
        .count();
    inits == 1 && reads + inits == references.len()
}

/// `hasMutationInProperty`: a write through a member of the variable, or a mutating array method called on it.
fn mutated_in_property(scopes: &Scopes, symbol: oxc_semantic::SymbolId, depth: usize) -> bool {
    scopes.references(symbol).into_iter().any(|reference| {
        let mut node = reference.identifier;
        while let Some(parent) = node.parent().filter(|parent| parent.is("MemberExpression")) {
            node = parent;
        }
        let Some(parent) = node.parent() else { return false };
        let written = (parent.is("AssignmentExpression") && parent.node("left") == Some(node))
            || (parent.is("UpdateExpression") && parent.node("argument") == Some(node));
        let called = parent.is("CallExpression") && parent.node("callee") == Some(node) && node.is("MemberExpression");
        let method = called
            .then(|| {
                node.node("property")
                    .and_then(|property| property_key(scopes, node, property, depth))
            })
            .flatten();
        written || method.is_some_and(|method| MUTATING_METHODS.contains(&method.as_str()))
    })
}
