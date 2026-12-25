//! `lodash.mts`: a keyed search written with lodash.
use super::comparison::{Comparison, callback_comparison, is_constant_value};
use crate::typescript::rules::repeated_runs::{member_name, unwrapped};
use crate::typescript::rules::repeated_work::first_def;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;

const METHODS: &[&str] = &["filter", "find", "findIndex", "some"];
const PACKAGES: &[&str] = &["lodash", "lodash-es"];

fn import_of<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<(Node<'v>, String)> {
    let definition = first_def(scopes, identifier).filter(|definition| definition.kind == DefKind::ImportBinding)?;
    let declaration = definition
        .node
        .parent()
        .filter(|declaration| declaration.is("ImportDeclaration"))?;
    Some((definition.node, declaration.node("source")?.text("value")?.into_owned()))
}

fn is_whole_import(specifier: Node) -> bool {
    specifier.is("ImportDefaultSpecifier") || specifier.is("ImportNamespaceSpecifier")
}

fn method_module(source: &str) -> Option<String> {
    let (package, name) = source.split_once('/')?;
    let word = !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');
    (PACKAGES.contains(&package) && word).then(|| name.to_string())
}

fn method_of<'v>(scopes: &Scopes<'_, 'v>, callee: Node<'v>) -> Option<String> {
    if callee.is("Identifier") {
        let (specifier, source) = import_of(scopes, callee)?;
        if specifier.is("ImportSpecifier") {
            let imported = specifier
                .node("imported")
                .filter(|imported| imported.is("Identifier"))?;
            return imported
                .name()
                .filter(|_| PACKAGES.contains(&source.as_str()))
                .map(Cow::into_owned);
        }
        return is_whole_import(specifier).then(|| method_module(&source)).flatten();
    }
    if !callee.is("MemberExpression") {
        return None;
    }
    let object = unwrapped(callee.node("object")?);
    let (specifier, source) = object.is("Identifier").then(|| import_of(scopes, object)).flatten()?;
    (PACKAGES.contains(&source.as_str()) && is_whole_import(specifier))
        .then(|| member_name(callee))
        .flatten()
}

fn single(key: String, value: Node<'_>) -> Option<Comparison<'_>> {
    (!is_constant_value(value)).then(|| Comparison {
        keys: vec![key],
        compared: vec![value],
    })
}

fn matcher_comparison(matcher: Node) -> Option<Comparison> {
    if matcher.is("ObjectExpression") {
        let properties = matcher.nodes("properties");
        let [only] = properties.as_slice() else { return None };
        if !only.is("Property") || only.flag("computed") {
            return None;
        }
        let key = only.node("key").filter(|key| key.is("Identifier"))?;
        return single(key.name()?.into_owned(), only.node("value")?);
    }
    if matcher.is("ArrayExpression") {
        let elements = matcher.list("elements");
        let [Some(key), Some(value)] = elements.as_slice() else {
            return None;
        };
        let text = key.is("Literal") && matches!(key.get("value"), Value::Text(..));
        return single(text.then(|| key.text("value")).flatten()?.into_owned(), *value);
    }
    callback_comparison(matcher)
}

pub struct LodashLookup<'v> {
    pub list: Node<'v>,
    pub method: String,
    pub comparison: Comparison<'v>,
}

pub fn lodash_lookup<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Option<LodashLookup<'v>> {
    let method =
        method_of(scopes, unwrapped(call.node("callee")?)).filter(|method| METHODS.contains(&method.as_str()))?;
    let arguments = call.list("arguments");
    let [Some(list), Some(matcher)] = arguments.as_slice() else {
        return None;
    };
    Some(LodashLookup {
        list: unwrapped(*list),
        method,
        comparison: matcher_comparison(*matcher)?,
    })
}

/// Whether a name is only read, as the list lodash walks.
pub fn reads_as_lodash_list<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let Some(call) = node.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    if call.list("arguments").first().copied().flatten() != Some(node) {
        return false;
    }
    let method = call
        .node("callee")
        .and_then(|callee| method_of(scopes, unwrapped(callee)));
    method.is_some_and(|method| METHODS.contains(&method.as_str()) || method == "forEach" || method == "map")
}
