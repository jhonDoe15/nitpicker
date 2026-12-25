//! `purity/fresh-promises.mts`: which expressions build a new promise.
use super::async_exports::export_is_async_function;
use crate::typescript::resolve::Modules;
use crate::typescript::rules::react::state::is_write;
use crate::typescript::rules::react::{is_function, name_of, references_of, string_of};
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::path::Path;

const TYPE_ASSERTIONS: [&str; 3] = ["TSAsExpression", "TSSatisfiesExpression", "TSTypeAssertion"];
const COMBINATORS: [&str; 4] = ["all", "allSettled", "race", "any"];
const CHAIN_METHODS: [&str; 3] = ["then", "catch", "finally"];

/// The file and the scopes the lookups read.
pub struct Lookup<'c, 'a, 's> {
    pub scopes: &'c Scopes<'a, 's>,
    pub filename: &'c str,
}

fn is_global(lookup: &Lookup, node: Node, name: &str) -> bool {
    node.is("Identifier") && node.name().as_deref() == Some(name) && defs(lookup.scopes, node).is_empty()
}

fn imported_name(definition: &Def) -> Option<String> {
    if definition.node.is("ImportDefaultSpecifier") {
        return Some("default".to_string());
    }
    if definition.node.is("ImportSpecifier") {
        name_of(definition.node.node("imported"))
    } else {
        None
    }
}

fn imports_async_function(lookup: &Lookup, definition: &Def) -> bool {
    let declaration = definition.node.parent().filter(|parent| parent.is("ImportDeclaration"));
    let (Some(declaration), Some(name)) = (declaration, imported_name(definition)) else {
        return false;
    };
    let Some(specifier) = declaration.node("source").and_then(string_of) else {
        return false;
    };
    let target = Modules::shared().project_file(&specifier, Path::new(lookup.filename));
    target.is_some_and(|file| export_is_async_function(&file, &name))
}

fn is_async_function(lookup: &Lookup, callee: Node) -> bool {
    let Some(variable) = variable_of(lookup.scopes, callee) else {
        return false;
    };
    let definitions = defs(lookup.scopes, callee);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    let reassigned = references_of(lookup.scopes, variable)
        .iter()
        .any(|reference| is_write(reference) && reference.identifier != definition.name);
    if reassigned {
        return false;
    }
    match definition.kind {
        DefKind::FunctionName => definition.node.flag("async"),
        DefKind::Variable => {
            let constant = definition.node.parent().and_then(|list| list.text("kind")).as_deref() == Some("const");
            let init = definition.node.node("init").filter(|init| is_function(*init));
            constant && init.is_some_and(|init| init.flag("async"))
        }
        DefKind::ImportBinding => imports_async_function(lookup, definition),
        _ => false,
    }
}

fn fresh_call(lookup: &Lookup, call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if is_function(callee) {
        return callee
            .flag("async")
            .then(|| "The inline async function returns".to_string());
    }
    if callee.is("Identifier") {
        let name = callee.name()?;
        return is_async_function(lookup, callee).then(|| format!("`{name}` is an async function and returns"));
    }
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return None;
    }
    let method = name_of(callee.node("property"));
    let is_promise = callee
        .node("object")
        .is_some_and(|object| is_global(lookup, object, "Promise"));
    let method = method.as_deref();
    if is_promise {
        return method
            .filter(|method| COMBINATORS.contains(method))
            .map(|method| format!("`Promise.{method}(...)` returns"));
    }
    method
        .filter(|method| CHAIN_METHODS.contains(method))
        .map(|method| format!("`.{method}(...)` returns"))
}

/// `freshPromise`: how the expression builds a promise, in the words the message starts with.
pub fn fresh_promise(lookup: &Lookup, expression: Node) -> Option<String> {
    let value = unwrap(expression, &TYPE_ASSERTIONS);
    if value.is("NewExpression") {
        let global = value
            .node("callee")
            .is_some_and(|callee| is_global(lookup, callee, "Promise"));
        return global.then(|| "`new Promise(...)` builds".to_string());
    }
    if value.is("CallExpression") {
        fresh_call(lookup, value)
    } else {
        None
    }
}
