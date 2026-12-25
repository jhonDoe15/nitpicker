//! `optionValue` of `process-options.mts` and `envKeys` of `child-calls.mts`: the environment a call hands to a child.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::wrapped_expression;
use crate::typescript::rules::runtime::processes::timeouts::keys::{is_null_literal, property_key_name};
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const ASSERTION_FORMS: [&str; 3] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];

pub enum EnvKeys<'v> {
    Unknown,
    Keys(HashMap<String, Node<'v>>),
}

enum Lookup<'v> {
    Unknown,
    Known(Option<Node<'v>>),
}

fn is_nothing(node: Option<Node>) -> bool {
    node.is_none_or(|node| {
        is_null_literal(node) || (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
    })
}

fn option_value<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>, key: &str) -> Lookup<'v> {
    let mut resolved = env.resolve_constant(options);
    while let Some(inner) = resolved.and_then(|resolved| wrapped_expression(resolved, &ASSERTION_FORMS)) {
        resolved = env.resolve_constant(Some(inner));
    }
    if is_nothing(resolved) {
        return Lookup::Known(None);
    }
    let Some(object) = resolved.filter(|resolved| resolved.is("ObjectExpression")) else {
        return Lookup::Unknown;
    };
    let mut found = Lookup::Known(None);
    for property in object.nodes("properties") {
        if property.is("SpreadElement") {
            found = Lookup::Unknown;
            continue;
        }
        let name = property_key_name(property);
        if name.as_deref() == Some(key) {
            found = Lookup::Known(property.node("value"));
        } else if property.flag("computed") && name.is_none() {
            found = Lookup::Unknown;
        }
    }
    found
}

fn is_process_env(node: Node) -> bool {
    let object = node.node("object");
    let property = node.node("property");
    node.is("MemberExpression")
        && !node.flag("computed")
        && object.is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("process"))
        && property.is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some("env"))
}

fn object_env_keys(env: Node) -> EnvKeys {
    let mut keys = HashMap::new();
    for property in env.nodes("properties") {
        if property.is("SpreadElement") {
            if property.node("argument").is_some_and(is_process_env) {
                continue;
            }
            return EnvKeys::Unknown;
        }
        let Some(name) = property_key_name(property) else {
            return EnvKeys::Unknown;
        };
        let Some(value) = property.node("value") else { continue };
        if name_of(Some(value)).as_deref() != Some("undefined") {
            keys.insert(name, value);
        }
    }
    EnvKeys::Keys(keys)
}

/// `envKeys`: the names the `env` option gives, with their values, or `Unknown` when it is not a plain object.
pub fn env_keys<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>) -> EnvKeys<'v> {
    let Lookup::Known(value) = option_value(env, options, "env") else {
        return EnvKeys::Unknown;
    };
    let resolved = env.resolve_constant(value);
    match resolved {
        None => EnvKeys::Keys(HashMap::new()),
        Some(resolved) if is_process_env(resolved) || name_of(Some(resolved)).as_deref() == Some("undefined") => {
            EnvKeys::Keys(HashMap::new())
        }
        Some(resolved) if resolved.is("ObjectExpression") => object_env_keys(resolved),
        Some(_) => EnvKeys::Unknown,
    }
}
