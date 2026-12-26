//! `process-options.mts`: what an options object of a child process call gives for a key.
use crate::typescript::rules::fan_out::resolve::{Env, static_key};
use crate::typescript::rules::runtime::processes::resolve::wrapped_expression;
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;

const ASSERTION_FORMS: [&str; 3] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];
const IGNORED_OUTPUT: [&str; 2] = ["ignore", "inherit"];

/// `OptionLookup`: either unknown, or the value node of the last property of the key (none when the key is absent).
#[derive(Clone, Copy)]
pub enum OptionLookup<'v> {
    Unknown,
    Known(Option<Node<'v>>),
}

/// `propertyKeyName` of `test-code-analysis.mts`: the name of an identifier key or the text of a literal key.
pub fn property_key_name(property: Node) -> Option<String> {
    let key = property.node("key")?;
    if key.is("Identifier") || key.is("Literal") {
        static_key(property)
    } else {
        None
    }
}

/// Whether a literal's value is `null`.
pub fn is_null_literal(node: Node) -> bool {
    node.is_null_value()
}

/// `resolvedThrough` with the assertion forms: constants followed, then `as`, `satisfies` and `!` looked through.
pub fn resolved_through<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> Option<Node<'v>> {
    let mut current = env.resolve_constant(node);
    while let Some(inner) = current.and_then(|current| wrapped_expression(current, &ASSERTION_FORMS)) {
        current = env.resolve_constant(Some(inner));
    }
    current
}

pub fn is_nothing(node: Option<Node>) -> bool {
    node.is_none_or(|node| {
        is_null_literal(node) || (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
    })
}

/// `optionValue`.
pub fn option_value<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>, key: &str) -> OptionLookup<'v> {
    let resolved = resolved_through(env, options);
    if is_nothing(resolved) {
        return OptionLookup::Known(None);
    }
    let Some(object) = resolved.filter(|resolved| resolved.is("ObjectExpression")) else {
        return OptionLookup::Unknown;
    };
    let mut found = OptionLookup::Known(None);
    for property in object.nodes("properties") {
        if property.is("SpreadElement") {
            found = OptionLookup::Unknown;
            continue;
        }
        let name = property_key_name(property);
        if name.as_deref() == Some(key) {
            found = OptionLookup::Known(property.node("value"));
        } else if property.flag("computed") && name.is_none() {
            found = OptionLookup::Unknown;
        }
    }
    found
}

fn literal_text<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> Option<String> {
    let value = env.resolve_constant(node)?;
    let text = value.is("Literal") && matches!(value.get("value"), Value::Text(..));
    if text {
        value.text("value").map(Cow::into_owned)
    } else {
        None
    }
}

/// `outputIgnored`: whether the options leave the output of the child unread.
pub fn output_ignored<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>) -> bool {
    let OptionLookup::Known(stdio) = option_value(env, options, "stdio") else {
        return true;
    };
    let Some(value) = env.resolve_constant(stdio) else {
        return false;
    };
    if value.is("ArrayExpression") {
        return value
            .list("elements")
            .get(1)
            .copied()
            .flatten()
            .is_some_and(|out| literal_text(env, Some(out)).as_deref() != Some("pipe"));
    }
    literal_text(env, Some(value)).is_none_or(|text| IGNORED_OUTPUT.contains(&text.as_str()))
}

/// `literalOption`: the literal an option resolves to.
pub fn literal_option<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>, key: &str) -> Option<Node<'v>> {
    let OptionLookup::Known(value) = option_value(env, options, key) else {
        return None;
    };
    env.resolve_constant(value).filter(|value| value.is("Literal"))
}

/// `staticText`: the string a literal or a plain template stands for, through constants.
pub fn static_text<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> Option<String> {
    let value = env.resolve_constant(node)?;
    if value.is("Literal") {
        return matches!(value.get("value"), Value::Text(..))
            .then(|| value.text("value").map(Cow::into_owned))
            .flatten();
    }
    if !value.is("TemplateLiteral") {
        return None;
    }
    let cooked = |quasi: Node| match quasi.get("value") {
        Value::Node(index) => value.view.at(index).text("cooked").map_or_default(Cow::into_owned),
        _ => String::new(),
    };
    Some(value.nodes("quasis").into_iter().map(cooked).collect())
}
