//! The `@eslint-react/var` and `@eslint-react/ast` helpers the leak rules read values through: `resolve`,
//! `resolveOrigin`, `resolveEnclosingAssignmentTarget`, `isInitializedFromReactNative`, `Compare.isEqual`,
//! `isValueEqual` and `isAssignmentTargetEqual`.
use super::give_up;
use crate::typescript::rules::react_x::{TYPE_EXPRESSIONS, unwrap};
use crate::typescript::rules::runtime::globals::is_built_in_value;
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::static_value::calls::take_unsure;
use crate::typescript::rules::support::static_value::{Js, static_value};
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;

const THIS_BLOCKS: [&str; 4] = ["FunctionDeclaration", "FunctionExpression", "ClassBody", "Program"];
const NATIVE_NAMES: [&str; 3] = ["react_native", "reactnative", "rn"];
const MAX_NAMES: usize = 256;

fn past_types(node: Node) -> Node {
    if TYPE_EXPRESSIONS.contains(&node.kind()) {
        unwrap(node)
    } else {
        node
    }
}

fn first_def<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Def<'s>> {
    defs(scopes, identifier).into_iter().next()
}

/// `resolve`: the value a name is given where it is declared, `None` for a parameter, an import or a destructured
/// name.
pub fn resolve<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let definition = first_def(scopes, identifier)?;
    match definition.kind {
        DefKind::FunctionName | DefKind::ClassName => Some(definition.node),
        DefKind::Variable if definition.node.node("id") == Some(definition.name) => definition
            .node
            .node("init")
            .filter(|init| !init.is("VariableDeclaration")),
        DefKind::Other => enum_value(definition.node),
        _ => None,
    }
}

/// `resolveOrigin`: like `resolve`, with a destructured name's initializer, a parameter's function and an import's
/// specifier.
pub fn resolve_origin<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let definition = first_def(scopes, identifier)?;
    match definition.kind {
        DefKind::FunctionName | DefKind::ClassName | DefKind::ImportBinding => Some(definition.node),
        DefKind::Variable => definition
            .node
            .node("init")
            .filter(|init| !init.is("VariableDeclaration")),
        DefKind::Parameter => Some(definition.node).filter(|function| is_function(*function)),
        DefKind::Other => enum_value(definition.node),
        _ => None,
    }
}

fn enum_value(node: Node) -> Option<Node> {
    match node.kind() {
        "TSEnumDeclaration" => Some(node),
        "TSEnumMember" => node.node("initializer"),
        _ => None,
    }
}

/// `resolveEnclosingAssignmentTarget`: what the closest declaration, assignment, class field or default export
/// around the node writes, stopping at a block.
pub fn enclosing_target(node: Node) -> Option<Node> {
    for current in std::iter::once(node).chain(node.ancestors()) {
        match current.kind() {
            "VariableDeclarator" => return current.node("id"),
            "AssignmentExpression" => return current.node("left"),
            "PropertyDefinition" => return current.node("key"),
            "ExportDefaultDeclaration" => return current.node("declaration"),
            "BlockStatement" | "Program" => return None,
            _ => {}
        }
    }
    None
}

/// `isInitializedFromReactNative(name, getScope(node))`.
pub fn from_react_native(scopes: &Scopes, name: &str, node: Node) -> bool {
    let mut seen = Vec::new();
    NATIVE_NAMES.contains(&name.to_lowercase().as_str())
        || import_source(scopes, name, node, &mut seen).is_some_and(|source| source.starts_with("react-native"))
}

/// `resolveImportSource`: the module a name comes from, through its last definition.
fn import_source(scopes: &Scopes, name: &str, node: Node, seen: &mut Vec<String>) -> Option<String> {
    if seen.iter().any(|known| known == name) || seen.len() > MAX_NAMES {
        return None;
    }
    seen.push(name.to_string());
    let symbol = scopes.find_by_name(name, node)?;
    let mut found = scopes.defs(symbol);
    found.sort_by_key(|definition| (definition.kind != DefKind::Parameter, definition.name.start()));
    let definition = found.pop()?;
    if let Some(init) = definition
        .node
        .node("init")
        .filter(|_| definition.node.is("VariableDeclarator"))
    {
        let init = unwrap(init);
        let object = init
            .node("object")
            .filter(|object| init.is("MemberExpression") && object.is("Identifier"));
        if let Some(object) = object {
            return import_source(scopes, &object.name()?, node, seen);
        }
        if init.is("Identifier") {
            return import_source(scopes, &init.name()?, node, seen);
        }
        let first = require_arguments(init)?.into_iter().next()?;
        return first
            .text("value")
            .filter(|_| first.is("Literal") && matches!(first.get("value"), Value::Text(..)))
            .map(Cow::into_owned);
    }
    let declaration = definition
        .node
        .parent()
        .filter(|parent| parent.is("ImportDeclaration"))?;
    declaration.node("source")?.text("value").map(Cow::into_owned)
}

/// `getRequireExpressionArguments`.
fn require_arguments(node: Node) -> Option<Vec<Node>> {
    let node = unwrap(node);
    match node.kind() {
        "CallExpression" => {
            let callee = unwrap(node.node("callee")?);
            (callee.is("Identifier") && callee.name().as_deref() == Some("require")).then(|| node.nodes("arguments"))
        }
        "MemberExpression" => require_arguments(node.node("object")?),
        _ => None,
    }
}

/// `node.value === other.value` on two `Literal`s: a regular expression is an object of its own, a bigint a number.
fn literal_equal(one: Node, other: Node) -> bool {
    if one.has("bigint") || other.has("bigint") {
        let digits = |node: Node| node.text("bigint").and_then(|text| big_number(&text));
        return one.has("bigint")
            && other.has("bigint")
            && digits(one)
                .zip(digits(other))
                .map_or_else(|| give_up(false), |(a, b)| a == b);
    }
    let regex = |node: Node| node.has("regex") && !node.is_null_value();
    if regex(one) || regex(other) {
        return false;
    }
    match (one.get("value"), other.get("value")) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a == b,
        (a @ Value::Text(..), b @ Value::Text(..)) => one.view.utf16(a) == other.view.utf16(b),
        _ => false,
    }
}

pub fn big_number(text: &str) -> Option<u128> {
    let digits: String = text.chars().filter(|character| *character != '_').collect();
    let lower = digits.to_ascii_lowercase();
    let (radix, body) = match lower.get(..2) {
        Some("0x") => (16, &lower[2..]),
        Some("0o") => (8, &lower[2..]),
        Some("0b") => (2, &lower[2..]),
        _ => (10, lower.as_str()),
    };
    u128::from_str_radix(body, radix).ok()
}

fn template_text(element: Node<'_>, key: &str) -> Option<Vec<u16>> {
    let Value::Node(at) = element.get("value") else {
        return None;
    };
    let value = element.view.at(at);
    value.view.utf16(value.get(key))
}

/// `Compare.isEqual`: the same code, compared by shape.
pub fn same(one: Node, other: Node) -> bool {
    let (one, other) = (past_types(one), past_types(other));
    if one == other {
        return true;
    }
    if one.kind() != other.kind() {
        return false;
    }
    let pair = |key: &str| one.node(key).zip(other.node(key)).is_some_and(|(a, b)| same(a, b));
    match one.kind() {
        "Literal" => literal_equal(one, other),
        "TemplateElement" => template_text(one, "raw") == template_text(other, "raw"),
        "TemplateLiteral" => {
            let (quasis, others) = (one.nodes("quasis"), other.nodes("quasis"));
            let (expressions, other_expressions) = (one.nodes("expressions"), other.nodes("expressions"));
            quasis.len() == others.len()
                && expressions.len() == other_expressions.len()
                && quasis
                    .iter()
                    .zip(&others)
                    .all(|(a, b)| template_text(*a, "raw") == template_text(*b, "raw"))
                && expressions.iter().zip(&other_expressions).all(|(a, b)| same(*a, *b))
        }
        "Identifier" | "PrivateIdentifier" | "JSXIdentifier" => one.name() == other.name(),
        "MemberExpression" => pair("property") && pair("object"),
        "CallExpression" => {
            let (arguments, others) = (one.list("arguments"), other.list("arguments"));
            one.flag("optional") == other.flag("optional")
                && arguments.len() == others.len()
                && pair("callee")
                && arguments
                    .iter()
                    .zip(&others)
                    .all(|(a, b)| a.zip(*b).is_some_and(|(a, b)| same(a, b)))
        }
        "JSXNamespacedName" => pair("namespace") && pair("name"),
        "JSXMemberExpression" => pair("object") && pair("property"),
        "JSXAttribute" => {
            pair("name")
                && match (one.node("value"), other.node("value")) {
                    (Some(a), Some(b)) => same(a, b),
                    (a, b) => a.is_none() && b.is_none(),
                }
        }
        "ThisExpression" => true,
        _ => false,
    }
}

/// `isAssignmentTargetEqual`.
pub fn target_equal<'s>(scopes: &Scopes<'_, 's>, one: Node<'s>, other: Node<'s>) -> bool {
    same(one, other) || value_equal(scopes, one, other)
}

/// `isValueEqual`: two expressions that hold the same value.
pub fn value_equal<'s>(scopes: &Scopes<'_, 's>, one: Node<'s>, other: Node<'s>) -> bool {
    let (one, other) = (past_types(one), past_types(other));
    if one == other {
        return true;
    }
    match (one.kind(), other.kind()) {
        ("Literal", "Literal") => literal_equal(one, other),
        ("TemplateElement", "TemplateElement") => template_text(one, "cooked") == template_text(other, "cooked"),
        ("Identifier", "Identifier") => names_equal(scopes, one, other),
        ("MemberExpression", "MemberExpression") => {
            let (Some(property), Some(other_property)) = (one.node("property"), other.node("property")) else {
                return false;
            };
            let properties = if one.flag("computed") && other.flag("computed") {
                value_equal(scopes, property, other_property)
            } else {
                same(property, other_property)
            };
            properties
                && one
                    .node("object")
                    .zip(other.node("object"))
                    .is_some_and(|(a, b)| value_equal(scopes, a, b))
        }
        ("ThisExpression", "ThisExpression") => {
            let block = |node: Node| {
                node.ancestors()
                    .find(|ancestor| THIS_BLOCKS.contains(&ancestor.kind()))
                    .map(|block| block.index)
            };
            scopes.scope_at(one.start()) == scopes.scope_at(other.start()) || block(one) == block(other)
        }
        _ => static_equal(scopes, one, other),
    }
}

/// The last case of `isValueEqual`: two static values that are `===`. A side with no value, and no doubt about it,
/// settles the answer whatever the other side is.
fn static_equal(scopes: &Scopes, one: Node, other: Node) -> bool {
    if take_unsure() {
        give_up(());
    }
    let a = static_value(scopes, one);
    let unsure_a = take_unsure();
    let b = static_value(scopes, other);
    let unsure_b = take_unsure();
    if (a.is_none() && !unsure_a) || (b.is_none() && !unsure_b) {
        return false;
    }
    let (Some(a), Some(b)) = (a, b) else {
        return give_up(false);
    };
    if unsure_a || unsure_b {
        return give_up(false);
    }
    match (&a, &b) {
        (Js::Function(x), Js::Function(y)) => x == y,
        (Js::Regex(_), Js::Regex(_)) => give_up(false),
        (
            Js::Array(_) | Js::Object(_) | Js::Function(_) | Js::Regex(_) | Js::Set(_) | Js::Map(_) | Js::Iterator(_),
            _,
        )
        | (
            _,
            Js::Array(_) | Js::Object(_) | Js::Function(_) | Js::Regex(_) | Js::Set(_) | Js::Map(_) | Js::Iterator(_),
        ) => false,
        (Js::Num(x), Js::Num(y)) => x == y,
        _ => a == b,
    }
}

/// The `Identifier` pair of `isValueEqual`: parameters at one place of callbacks given to the same callee, `for of`
/// bindings of the same iterable, or one variable. ESLint also knows the global variables of its configuration, which
/// the engine knows only for the built-in values of the language: a pair of the same other global name goes back.
fn names_equal<'s>(scopes: &Scopes<'_, 's>, one: Node<'s>, other: Node<'s>) -> bool {
    let callback = |node: Node<'s>| {
        resolve_origin(scopes, node)
            .filter(|origin| is_function(*origin) && origin.parent().is_some_and(|parent| parent.is("CallExpression")))
    };
    if let (Some(function), Some(other_function)) = (callback(one), callback(other)) {
        let callee = |function: Node<'s>| function.parent().and_then(|call| call.node("callee"));
        if !callee(function)
            .zip(callee(other_function))
            .is_some_and(|(a, b)| same(a, b))
        {
            return false;
        }
        let place =
            |function: Node, name: Node| function.nodes("params").into_iter().position(|param| same(param, name));
        let (at, other_at) = (place(function, one), place(other_function, other));
        return at.is_some() && at == other_at;
    }
    let (variable, other_variable) = (variable_of(scopes, one), variable_of(scopes, other));
    let looped = |node: Node<'s>| -> Option<Node<'s>> {
        let definition = first_def(scopes, node).filter(|definition| definition.kind == DefKind::Variable)?;
        definition
            .node
            .parent()?
            .parent()
            .filter(|statement| statement.is("ForOfStatement"))
    };
    if let (Some(statement), Some(other_statement)) = (looped(one), looped(other)) {
        let kinds =
            statement.node("left").map(|left| left.kind()) == other_statement.node("left").map(|left| left.kind());
        if !kinds
            || !statement
                .node("right")
                .zip(other_statement.node("right"))
                .is_some_and(|(a, b)| same(a, b))
        {
            return false;
        }
        return statement != other_statement || (variable.is_some() && variable == other_variable);
    }
    if variable.is_none() && other_variable.is_none() && one.name() == other.name() {
        return one.name().is_some_and(|name| is_built_in_value(&name)) || give_up(false);
    }
    variable.is_some() && variable == other_variable
}
