use crate::typescript::rules::runtime::catch_names::defs_of;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const NAMES: &[&str] = &["debounce", "throttle"];

/// `/^(lodash([.\-/].*)?|es-toolkit(\/.*)?|throttle-debounce|just-(debounce-it|throttle)|underscore)$/u`.
fn is_library(source: &str) -> bool {
    let rest_ok = |rest: &str| !rest.chars().any(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'));
    let lodash = source
        .strip_prefix("lodash")
        .is_some_and(|rest| rest.is_empty() || (rest.starts_with(['.', '-', '/']) && rest_ok(&rest[1..])));
    let toolkit = source
        .strip_prefix("es-toolkit")
        .is_some_and(|rest| rest.is_empty() || (rest.starts_with('/') && rest_ok(&rest[1..])));
    lodash
        || toolkit
        || matches!(
            source,
            "throttle-debounce" | "just-debounce-it" | "just-throttle" | "underscore"
        )
}

fn definitions_of<'v>(
    scopes: &Scopes<'_, 'v>,
    at: Node<'v>,
    name: &str,
) -> Vec<crate::typescript::rules::support::scope::Def<'v>> {
    scopes
        .variable_by_name(name, at.start())
        .map(|variable| defs_of(scopes, variable))
        .unwrap_or_default()
}

fn from_library(definition: &crate::typescript::rules::support::scope::Def) -> bool {
    definition.kind == DefKind::ImportBinding
        && definition.node.parent().is_some_and(|parent| {
            parent.is("ImportDeclaration")
                && parent
                    .node("source")
                    .and_then(|source| source.text("value"))
                    .is_some_and(|value| is_library(&value))
        })
}

fn is_local_function(definition: &crate::typescript::rules::support::scope::Def) -> bool {
    definition.kind == DefKind::FunctionName
        || (definition.kind == DefKind::Variable
            && definition
                .node
                .node("init")
                .is_some_and(|init| matches!(init.kind(), "ArrowFunctionExpression" | "FunctionExpression")))
}

/// The `debounce` or `throttle` a call creates a function with, from a library or a local function.
pub fn debounce_name<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        let name = name_of(Some(callee)).filter(|name| NAMES.contains(&name.as_str()))?;
        let found = definitions_of(scopes, call, &name);
        return (!found.is_empty()
            && found
                .iter()
                .all(|definition| from_library(definition) || is_local_function(definition)))
        .then_some(name);
    }
    let object = callee
        .node("object")
        .filter(|object| callee.is("MemberExpression") && !callee.flag("computed") && object.is("Identifier"))?;
    let property = name_of(callee.node("property")).filter(|name| NAMES.contains(&name.as_str()))?;
    let found = definitions_of(scopes, call, &name_of(Some(object))?);
    (!found.is_empty() && found.iter().all(from_library)).then_some(property)
}
