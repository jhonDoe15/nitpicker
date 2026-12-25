//! Conditions on the length of a text and on a separator that cuts it into lines.
use super::super::Facts;
use super::super::origins::values_of;
use crate::typescript::rules::repeated_runs::{called_member, member_name, unwrapped};
use crate::typescript::rules::support::view::Node;

/// The last words of names whose text is a line or a few.
const SHORT: [&str; 32] = [
    "branch",
    "cause",
    "code",
    "date",
    "description",
    "err",
    "error",
    "hash",
    "heading",
    "id",
    "key",
    "label",
    "line",
    "message",
    "msg",
    "name",
    "path",
    "reason",
    "ref",
    "row",
    "sha",
    "stack",
    "status",
    "subject",
    "subtitle",
    "summary",
    "tag",
    "title",
    "tooltip",
    "url",
    "version",
    "warning",
];
/// Methods that give a piece of a text with a stated end.
const CUTS: [&str; 5] = ["at", "charAt", "slice", "substr", "substring"];
/// How many names in a row are followed to their values.
const DEEPEST: usize = 4;

/// The last word of a name: `message` of `commitMessage` and of `COMMIT_MESSAGE`.
fn last_word(name: &str) -> String {
    if let Some((_, last)) = name.trim_end_matches('_').rsplit_once('_') {
        return last.to_lowercase();
    }
    let is_constant = !name.contains(char::is_lowercase);
    let start = name.rfind(char::is_uppercase).filter(|_| !is_constant).unwrap_or(0);
    name[start..].to_lowercase()
}

fn is_short_name(name: &str) -> bool {
    SHORT.contains(&last_word(name).as_str())
}

fn is_long(facts: Facts, text: Node, depth: usize) -> bool {
    let text = unwrapped(text);
    let any = |keys: [&str; 2]| keys.iter().filter_map(|key| text.node(key)).any(|part| is_long(facts, part, depth));
    match text.kind() {
        "Literal" => false,
        "TemplateLiteral" => text.nodes("expressions").into_iter().any(|part| is_long(facts, part, depth)),
        "ConditionalExpression" => any(["consequent", "alternate"]),
        "LogicalExpression" | "BinaryExpression" => any(["left", "right"]),
        "AwaitExpression" => text.node("argument").is_some_and(|value| is_long(facts, value, depth)),
        "Identifier" => {
            let is_short = text.name().is_some_and(|name| is_short_name(&name));
            let values = values_of(facts, text);
            !is_short
                && (values.is_empty()
                    || depth == DEEPEST
                    || values.into_iter().any(|value| is_long(facts, value, depth + 1)))
        }
        "MemberExpression" => member_name(text).is_none_or(|name| !is_short_name(&name)),
        "CallExpression" => is_long_answer(facts, text, depth),
        _ => true,
    }
}

fn is_long_answer(facts: Facts, call: Node, depth: usize) -> bool {
    let arguments = call.nodes("arguments");
    if let Some(member) = called_member(call) {
        let Some(name) = member_name(member) else { return true };
        let is_cut = CUTS.contains(&name.as_str()) && (arguments.len() == 2 || name.ends_with("At") || name == "at");
        let is_of_text = name.starts_with("trim") || name.starts_with("to") || name.starts_with("replace");
        let object = member.node("object").filter(|_| is_of_text || name == "slice");
        return !is_cut && !is_short_name(&name) && object.is_none_or(|object| is_long(facts, object, depth));
    }
    let name = call.node("callee").and_then(|callee| callee.name());
    match name.as_deref() {
        Some("String") => arguments.first().is_some_and(|value| is_long(facts, *value, depth)),
        Some(name) => !is_short_name(name),
        None => true,
    }
}

pub fn can_be_long(facts: Facts, text: Node) -> bool {
    is_long(facts, text, 0)
}

/// A string or a regular expression that names a line break, or the `EOL` of `node:os`.
pub fn has_line_break(facts: Facts, separator: Node) -> bool {
    let is_break = |value: Node| {
        let source = facts.source(value).replace("\\\\", "");
        match value.kind() {
            "Literal" => source.contains("\\n") && !source.contains("[^"),
            "TemplateLiteral" => value.nodes("expressions").is_empty() && source.contains("\\n"),
            "MemberExpression" => member_name(value).as_deref() == Some("EOL"),
            _ => false,
        }
    };
    let values = values_of(facts, separator);
    let is_named = values.is_empty() && separator.name().as_deref() == Some("EOL");
    is_named || (!values.is_empty() && values.into_iter().all(is_break))
}
