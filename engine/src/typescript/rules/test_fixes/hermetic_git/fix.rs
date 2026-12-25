//! `hermeticFix` of `hermetic-git-fix.mts`: the `env` option added to the options object, or the missing git
//! variables added to the `env` object written in place. An inherited `process.env` loses its `GIT_` variables.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{adding_property, is_plain_object, key_name};
use crate::typescript::rules::support::view::Node;

const HERMETIC_VALUES: [(&str, &str); 2] = [("GIT_CONFIG_GLOBAL", "'/dev/null'"), ("GIT_CONFIG_NOSYSTEM", "'1'")];
const WITHOUT_INHERITED_GIT: &str = "...Object.fromEntries(Object.keys(process.env).filter((name) => name.startsWith('GIT_')).map((name) => [name, undefined]))";

fn assignments(keys: &[Option<String>]) -> Vec<String> {
    let missing = HERMETIC_VALUES
        .iter()
        .filter(|(key, _)| !keys.iter().any(|known| known.as_deref() == Some(*key)));
    missing.map(|(key, value)| format!("{key}: {value}")).collect()
}

fn is_plain_object_allowing_spreads(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("ObjectExpression")
            && node.nodes("properties").into_iter().all(|property| {
                property.is("SpreadElement")
                    || (!property.flag("computed") && property.text("kind").as_deref() == Some("init"))
            })
    })
}

fn is_process_env_spread(context: &Context, property: Node) -> bool {
    property.is("SpreadElement")
        && property.node("argument").is_some_and(|argument| {
            context.file.text[argument.start() as usize..argument.end() as usize] == *"process.env"
        })
}

fn may_carry_git(context: &Context, property: Node) -> bool {
    if property.is("SpreadElement") {
        !is_process_env_spread(context, property)
    } else {
        key_name(property).is_some_and(|key| key.starts_with("GIT_"))
    }
}

/// execa merges `process.env` into the `env` it is given.
fn merges_env(options: Node) -> bool {
    options
        .parent()
        .and_then(|call| call.node("callee"))
        .and_then(|callee| callee.name())
        .is_some_and(|name| name.starts_with("execa"))
}

fn completing(context: &Context, value: Node, missing: &str, merged: bool) -> Option<Edit> {
    let properties = value.nodes("properties");
    let last = properties.last().copied();
    if let Some((at, last)) = properties
        .iter()
        .rposition(|property| is_process_env_spread(context, *property))
        .zip(last)
    {
        if properties[..at]
            .iter()
            .any(|property| may_carry_git(context, *property))
        {
            return None;
        }
        let spread = properties[at];
        let after = &context.file.text[spread.end() as usize..last.end() as usize];
        return Some(Edit::replace(
            spread.end(),
            last.end(),
            format!(", {WITHOUT_INHERITED_GIT}{after}, {missing}"),
        ));
    }
    if !merged {
        return adding_property(context, value, missing);
    }
    let Some((first, last)) = properties.first().copied().zip(last) else {
        return adding_property(context, value, &format!("{WITHOUT_INHERITED_GIT}, {missing}"));
    };
    let written = &context.file.text[first.start() as usize..last.end() as usize];
    Some(Edit::replace(
        first.start(),
        last.end(),
        format!("{WITHOUT_INHERITED_GIT}, {written}, {missing}"),
    ))
}

pub fn hermetic_fix(context: &Context, options: Option<Node>) -> Option<Edit> {
    if !is_plain_object(options) {
        return None;
    }
    let options = options?;
    let environment = options
        .nodes("properties")
        .into_iter()
        .find(|property| key_name(*property).as_deref() == Some("env"));
    let Some(environment) = environment else {
        let mut words = vec!["...process.env".to_string(), WITHOUT_INHERITED_GIT.to_string()];
        words.extend(assignments(&[]));
        return adding_property(context, options, &format!("env: {{ {} }}", words.join(", ")));
    };
    let value = environment
        .node("value")
        .filter(|value| is_plain_object_allowing_spreads(Some(*value)))?;
    let keys: Vec<Option<String>> = value.nodes("properties").into_iter().map(key_name).collect();
    let missing = assignments(&keys).join(", ");
    if missing.is_empty() {
        None
    } else {
        completing(context, value, &missing, merges_env(options))
    }
}
