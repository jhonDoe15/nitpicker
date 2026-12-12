//! `hermeticFix` of `hermetic-git-fix.mts`: the `env` option added to the options object, or the missing git
//! variables added to the `env` object written in place.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{adding_property, is_plain_object, key_name};
use crate::typescript::rules::support::view::Node;

const HERMETIC_VALUES: [(&str, &str); 2] = [("GIT_CONFIG_GLOBAL", "'/dev/null'"), ("GIT_CONFIG_NOSYSTEM", "'1'")];

fn assignments(keys: &[Option<String>]) -> Vec<String> {
    let missing = HERMETIC_VALUES.iter().filter(|(key, _)| !keys.iter().any(|known| known.as_deref() == Some(*key)));
    missing.map(|(key, value)| format!("{key}: {value}")).collect()
}

fn is_plain_object_allowing_spreads(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("ObjectExpression")
            && node.nodes("properties").into_iter().all(|property| {
                property.is("SpreadElement") || (!property.flag("computed") && property.text("kind").as_deref() == Some("init"))
            })
    })
}

pub fn hermetic_fix(context: &Context, options: Option<Node>) -> Option<Edit> {
    if !is_plain_object(options) {
        return None;
    }
    let options = options?;
    let environment = options.nodes("properties").into_iter().find(|property| key_name(*property).as_deref() == Some("env"));
    let Some(environment) = environment else {
        let mut words = vec!["...process.env".to_string()];
        words.extend(assignments(&[]));
        return adding_property(context, options, &format!("env: {{ {} }}", words.join(", ")));
    };
    let value = environment.node("value").filter(|value| is_plain_object_allowing_spreads(Some(*value)))?;
    let keys: Vec<Option<String>> = value.nodes("properties").into_iter().map(key_name).collect();
    let missing = assignments(&keys);
    if missing.is_empty() { None } else { adding_property(context, value, &missing.join(", ")) }
}
