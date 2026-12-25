//! `winston-formats.mts`: whether a winston logger's options include `format.splat()`, so `%` placeholders are
//! filled; `unknown` when a `format` or `transports` value cannot be followed.
use super::origins::Origins;
use crate::typescript::rules::security_values::{defs, unwrapped};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::urls::values::string_value;
use std::collections::HashSet;

const MAX_NODES: usize = 400;
const SENSITIVE_KEYS: [&str; 2] = ["format", "transports"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Splat {
    Yes,
    No,
    Unknown,
}

#[derive(Default)]
struct Walk {
    splat: bool,
    unresolved: bool,
}

/// `calleeName`: an identifier's name, or a plain member's property name.
fn callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"))?;
    property.name().map(|name| name.into_owned())
}

fn key_name(property: Node) -> Option<String> {
    let key = property.node("key")?;
    if !property.flag("computed") && key.is("Identifier") {
        return key.name().map(|name| name.into_owned());
    }
    string_value(Some(key))
}

fn initializer_of<'s>(origins: &Origins<'_, '_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    let definitions = defs(origins.scopes, node);
    let definition = definitions
        .first()
        .filter(|definition| definition.kind == DefKind::Variable)?;
    definition.node.node("init")
}

fn steps_of<'s>(
    origins: &Origins<'_, '_, 's>,
    node: Node<'s>,
    sensitive: bool,
    walk: &mut Walk,
) -> Vec<(Node<'s>, bool)> {
    let children = |nodes: Vec<Node<'s>>| {
        nodes
            .into_iter()
            .map(|child| (unwrapped(child), sensitive))
            .collect::<Vec<_>>()
    };
    match node.kind() {
        "ObjectExpression" => {
            let mut found = Vec::new();
            for property in node.nodes("properties") {
                if property.is("SpreadElement") {
                    walk.unresolved = true;
                    continue;
                }
                let marked = sensitive || key_name(property).is_some_and(|key| SENSITIVE_KEYS.contains(&key.as_str()));
                found.extend(property.node("value").map(|value| (unwrapped(value), marked)));
            }
            found
        }
        "ArrayExpression" => children(node.nodes("elements")),
        "CallExpression" => {
            walk.splat = walk.splat || node.node("callee").and_then(callee_name).as_deref() == Some("splat");
            if sensitive && !walk.unresolved {
                let module = node
                    .node("callee")
                    .and_then(|callee| origins.module_reference(callee))
                    .map(|reference| reference.module);
                walk.unresolved = !matches!(module.as_deref(), Some("winston" | "logform"));
            }
            children(node.nodes("arguments"))
        }
        "NewExpression" => children(node.nodes("arguments")),
        "Identifier" => {
            let initializer = initializer_of(origins, node);
            walk.unresolved = walk.unresolved || (sensitive && initializer.is_none());
            children(initializer.into_iter().collect())
        }
        kind => {
            let inert = matches!(kind, "Literal" | "TemplateLiteral" | "MemberExpression");
            walk.unresolved = walk.unresolved || (sensitive && !inert);
            Vec::new()
        }
    }
}

/// `splatOf`: what the options of `winston.createLogger(options)` say about `format.splat()`.
pub fn splat_of<'s>(origins: &Origins<'_, '_, 's>, options: Option<Node<'s>>) -> Splat {
    let Some(options) = options else { return Splat::No };
    let root = unwrapped(options);
    let mut walk = Walk::default();
    let mut pending = vec![(root, !root.is("ObjectExpression"))];
    let mut seen: HashSet<u32> = HashSet::new();
    let mut index = 0;
    while index < pending.len() {
        let (node, sensitive) = pending[index];
        index += 1;
        if !seen.contains(&node.index) && seen.len() < MAX_NODES {
            seen.insert(node.index);
            let next = steps_of(origins, node, sensitive, &mut walk);
            pending.extend(next);
        }
    }
    if walk.splat {
        Splat::Yes
    } else if walk.unresolved {
        Splat::Unknown
    } else {
        Splat::No
    }
}
