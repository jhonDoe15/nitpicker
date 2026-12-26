//! What the type tracker reads from single nodes: literals, array and object expressions, operators and property
//! keys.
use super::super::super::source::values::string_literal;
use super::Tracker;
use super::data::{self, Return, Ty, array, build, function, has, of_node};
use super::tables::Builtin;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::static_value::{Js, coerce::string_of, static_string};
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;
use std::rc::Rc;

impl<'v> Tracker<'_, '_, 'v> {
    pub(super) fn binary(&self, node: Node<'v>) -> Option<Ty<'v>> {
        let operator = node.text("operator")?;
        let pair = || {
            (
                node.node("left").and_then(|left| self.get(left)),
                node.node("right").and_then(|right| self.get(right)),
            )
        };
        match operator.as_ref() {
            "==" | "!=" | "===" | "!==" | "<" | "<=" | ">" | ">=" | "in" | "instanceof" => Some(Ty::Bool),
            "<<" | ">>" | ">>>" => Some(Ty::Num),
            "-" | "*" | "/" | "%" | "^" | "**" | "&" | "|" => {
                let (left, right) = pair();
                let mut found = Vec::new();
                if has(left.as_ref(), "Number") || has(right.as_ref(), "Number") {
                    found.push(Some(Ty::Num));
                }
                if has(left.as_ref(), "BigInt") && has(right.as_ref(), "BigInt") {
                    found.push(Some(Ty::BigInt));
                }
                if found.is_empty() {
                    found = vec![Some(Ty::Num), Some(Ty::BigInt)];
                }
                build(self, found)
            }
            "+" => {
                let (left, right) = pair();
                let mut found = Vec::new();
                if has(left.as_ref(), "String") || has(right.as_ref(), "String") {
                    found.push(Some(Ty::Str));
                }
                if has(left.as_ref(), "Number") && has(right.as_ref(), "Number") {
                    found.push(Some(Ty::Num));
                }
                if has(left.as_ref(), "BigInt") && has(right.as_ref(), "BigInt") {
                    found.push(Some(Ty::BigInt));
                }
                if found.is_empty() {
                    found = vec![Some(Ty::Str), Some(Ty::Num), Some(Ty::BigInt)];
                }
                build(self, found)
            }
            _ => None,
        }
    }

    pub(super) fn unary(&self, node: Node<'v>) -> Option<Ty<'v>> {
        match node.text("operator")?.as_ref() {
            "!" | "delete" => Some(Ty::Bool),
            "void" => Some(Ty::Name("undefined")),
            "typeof" => Some(Ty::Str),
            "+" | "-" | "~" => {
                let argument = node.node("argument").and_then(|argument| self.get(argument));
                let mut found = Vec::new();
                if has(argument.as_ref(), "Number") {
                    found.push(Some(Ty::Num));
                }
                if has(argument.as_ref(), "BigInt") {
                    found.push(Some(Ty::BigInt));
                }
                if found.is_empty() {
                    found = vec![Some(Ty::Num), Some(Ty::BigInt)];
                }
                build(self, found)
            }
            _ => None,
        }
    }
}

pub(super) fn unknown_function<'v>() -> Ty<'v> {
    function(Return::Builtin(Builtin::Unknown))
}

pub(super) fn literal(node: Node<'_>) -> Option<Ty<'_>> {
    if matches!(node.get("regex"), Value::Node(_)) {
        return Some(Ty::RegExp);
    }
    if node.has("bigint") && node.text("bigint").is_some() {
        return Some(Ty::BigInt);
    }
    match node.get("value") {
        Value::Text(..) => Some(Ty::Str),
        Value::Bool(_) => Some(Ty::Bool),
        Value::Number(_) => Some(Ty::Num),
        Value::Null => Some(Ty::Name("null")),
        _ => None,
    }
}

pub(super) fn array_of(node: Node<'_>) -> Ty<'_> {
    let elements = node.list("elements");
    let tuple = elements
        .iter()
        .all(|element| element.is_some_and(|element| !element.is("SpreadElement")));
    array(
        Rc::new(move |typer| {
            elements
                .iter()
                .map(|element| match element {
                    None => None,
                    Some(spread) if spread.is("SpreadElement") => spread
                        .node("argument")
                        .and_then(|argument| typer.type_of(argument))
                        .and_then(|own| own.iterate(typer)),
                    Some(element) => typer.type_of(*element),
                })
                .collect()
        }),
        tuple,
    )
}

/// The properties of an object literal, the last written first, as the plugin's generator yields them.
pub(super) fn object_of<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> data::Props<'v> {
    let mut named: Vec<Result<(String, Node<'v>), Node<'v>>> = Vec::new();
    for property in node.nodes("properties").into_iter().rev() {
        if property.is("SpreadElement") {
            named.extend(property.node("argument").map(Err));
            continue;
        }
        let Some(value) = property.node("value") else { continue };
        if matches!(
            value.kind(),
            "ObjectPattern" | "ArrayPattern" | "RestElement" | "AssignmentPattern"
        ) {
            continue;
        }
        if let Some(name) = property_key(scopes, property) {
            named.push(Ok((name, value)));
        }
    }
    Rc::new(move |typer| {
        let mut found = Vec::new();
        for item in &named {
            match item {
                Ok((name, value)) => found.push((name.clone(), of_node(*value))),
                Err(argument) => {
                    if let Some(Ty::Object(props)) = typer.type_of(*argument) {
                        found.extend(data::all_properties(typer, &props));
                    }
                }
            }
        }
        found
    })
}

/// `getPropertyName` of eslint-utils for a property of an object literal.
pub(super) fn property_key(scopes: &Scopes, property: Node) -> Option<String> {
    let key = property.node("key")?;
    if property.flag("computed") {
        return string_if_constant(scopes, key);
    }
    if key.is("Literal") {
        return match key.get("value") {
            Value::Text(..) => string_literal(key),
            Value::Number(number) => string_of(&Js::Num(number)),
            _ => string_if_constant(scopes, key),
        };
    }
    if key.is("PrivateIdentifier") {
        return None;
    }
    key.name().map(Cow::into_owned)
}

/// `getStringIfConstant` of eslint-utils.
pub(super) fn string_if_constant(scopes: &Scopes, node: Node) -> Option<String> {
    if node.is("Literal") {
        if let Value::Node(at) = node.get("regex") {
            let regex = node.view.at(at);
            return Some(format!("/{}/{}", regex.text("pattern")?, regex.text("flags")?));
        }
        if let Some(digits) = node.text("bigint") {
            return Some(digits.into_owned());
        }
    }
    static_string(scopes, node)
}

/// `getParamPath`: the name and position of a parameter, through the patterns that hold it.
pub(super) fn param_path(scopes: &Scopes, name: Option<String>, node: Node) -> Vec<(Option<String>, Option<usize>)> {
    let Some(parent) = node.parent() else {
        return vec![(name, None)];
    };
    match parent.kind() {
        "FunctionDeclaration" | "ArrowFunctionExpression" | "FunctionExpression" => {
            vec![(name, parent.nodes("params").iter().position(|param| *param == node))]
        }
        "AssignmentPattern" | "RestElement" => param_path(scopes, name, parent),
        "ArrayPattern" => {
            let index = parent
                .list("elements")
                .iter()
                .position(|element| *element == Some(node));
            let mut path = param_path(scopes, None, parent);
            path.push((name, index));
            path
        }
        "Property" => {
            let Some(object) = parent.parent() else {
                return vec![(name, None)];
            };
            let index = object
                .nodes("properties")
                .iter()
                .position(|property| *property == parent);
            let mut path = param_path(scopes, None, object);
            path.push((property_key(scopes, parent), index));
            path
        }
        _ => vec![(name, None)],
    }
}
