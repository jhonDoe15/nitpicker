//! `hermeticFix` of `hermetic-git-fix.mts`: the `env` option added to the options object, or the missing git
//! variables added to the `env` object written in place. An inherited `process.env` loses its `GIT_` variables.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{adding_property, is_plain_object, key_name};
use crate::typescript::rules::support::view::Node;

const HERMETIC_VALUES: [(&str, &str); 2] = [("GIT_CONFIG_GLOBAL", "'/dev/null'"), ("GIT_CONFIG_NOSYSTEM", "'1'")];
const WITHOUT_INHERITED_GIT: &str =
    "...Object.fromEntries(Object.keys(process.env).filter((name) => name.startsWith('GIT_')).map((name) => [name, undefined]))";

fn inherited_environment<'s>(context: &Context, value: Node<'s>) -> Option<Node<'s>> {
    value.nodes("properties").into_iter().rfind(|property| {
        property.is("SpreadElement")
            && property
                .node("argument")
                .is_some_and(|argument| context.file.text[argument.start() as usize..argument.end() as usize] == *"process.env")
    })
}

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
        let mut words = vec!["...process.env".to_string(), WITHOUT_INHERITED_GIT.to_string()];
        words.extend(assignments(&[]));
        return adding_property(context, options, &format!("env: {{ {} }}", words.join(", ")));
    };
    let value = environment.node("value").filter(|value| is_plain_object_allowing_spreads(Some(*value)))?;
    let keys: Vec<Option<String>> = value.nodes("properties").into_iter().map(key_name).collect();
    let missing = assignments(&keys).join(", ");
    if missing.is_empty() {
        return None;
    }
    let spread = inherited_environment(context, value);
    let Some((spread, last)) = spread.zip(value.nodes("properties").last().copied()) else {
        return adding_property(context, value, &missing);
    };
    let after = &context.file.text[spread.end() as usize..last.end() as usize];
    Some(Edit::replace(spread.end(), last.end(), format!(", {WITHOUT_INHERITED_GIT}{after}, {missing}")))
}
