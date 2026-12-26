//! The shared objects the rule knows: `Intl` formatters and Ajv constructors. Ported from
//! `reuse/kinds/construction-kinds.mts`.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

pub const INTL_PREFIX: &str = "Intl.";
pub const INTL_TYPES: [&str; 9] = [
    "Collator",
    "DateTimeFormat",
    "DisplayNames",
    "DurationFormat",
    "ListFormat",
    "NumberFormat",
    "PluralRules",
    "RelativeTimeFormat",
    "Segmenter",
];

/// `globalName`: the identifier is the given name and nothing in the file declares it.
pub fn global_name(scopes: &Scopes, node: Node, name: &str) -> bool {
    if !node.is("Identifier") || node.name().as_deref() != Some(name) {
        return false;
    }
    scopes
        .declared_named(node)
        .is_none_or(|symbol| scopes.defs(symbol).is_empty())
}

fn intl_type(scopes: &Scopes, callee: Node) -> Option<String> {
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return None;
    }
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    let owner = callee.node("object")?;
    let intl = global_name(scopes, owner, "Intl")
        || (owner.is("MemberExpression")
            && !owner.flag("computed")
            && owner
                .node("object")
                .is_some_and(|object| global_name(scopes, object, "globalThis"))
            && owner.node("property").and_then(|inner| inner.name()).as_deref() == Some("Intl"));
    let name = property.name()?;
    (intl && INTL_TYPES.contains(&name.as_ref())).then(|| format!("{INTL_PREFIX}{name}"))
}

fn is_ajv_source(source: &str) -> bool {
    source == "ajv" || source.starts_with("ajv/")
}

fn ajv_type(scopes: &Scopes, callee: Node) -> Option<String> {
    if !callee.is("Identifier") {
        return None;
    }
    let symbol = scopes.declared_named(callee)?;
    let defs = scopes.defs(symbol);
    let definition = defs.first()?;
    let declaration = definition
        .node
        .parent()
        .filter(|parent| definition.kind == DefKind::ImportBinding && parent.is("ImportDeclaration"))?;
    let source = declaration.node("source")?.text("value")?;
    is_ajv_source(&source)
        .then(|| callee.name().map(Cow::into_owned))
        .flatten()
}

pub fn shared_type(scopes: &Scopes, node: Node) -> Option<String> {
    let callee = node.node("callee")?;
    let intl = intl_type(scopes, callee);
    if node.is("NewExpression") {
        intl.or_else(|| ajv_type(scopes, callee))
    } else {
        intl
    }
}
