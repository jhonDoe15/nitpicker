//! `effect-no-manual-tagged-construction`: an object literal with a written `_tag: "..."`, unless it is a pattern
//! (through arrays, objects and properties) passed to a `Match` call.
use super::{effect_program, static_callee};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "effect-no-manual-tagged-construction";
const PATTERN_PARTS: [&str; 3] = ["ArrayExpression", "ObjectExpression", "Property"];

fn message(tag: &str) -> String {
    format!(
        "This object literal writes `_tag: \"{tag}\"` by hand, so nothing checks its other fields or keeps it in step with the type. Build it with the constructor of its type: a `Schema.TaggedClass` or `Schema.TaggedError`, a `Data.TaggedError` or `Data.TaggedClass`, or a `Data.taggedEnum` case. Patterns passed to `Match.when` are fine."
    )
}

fn is_tag_key(key: Node) -> bool {
    (key.is("Identifier") && key.name().as_deref() == Some("_tag"))
        || (key.is("Literal") && key.text("value").as_deref() == Some("_tag"))
}

/// The first non-computed `_tag` property whose value is a string literal, and that string.
fn literal_tag(object: Node) -> Option<(Node, String)> {
    object.nodes("properties").into_iter().find_map(|property| {
        if !property.is("Property") || property.flag("computed") || !property.node("key").is_some_and(is_tag_key) {
            return None;
        }
        let value = property.node("value").filter(|value| value.is("Literal"))?;
        Some((property, value.text("value")?.into_owned()))
    })
}

fn is_match_pattern(node: Node) -> bool {
    let holder = node
        .ancestors()
        .find(|ancestor| !PATTERN_PARTS.contains(&ancestor.kind()));
    holder
        .filter(|holder| holder.is("CallExpression"))
        .and_then(static_callee)
        .is_some_and(|(owner, _)| owner == "Match")
}

pub fn check(context: &mut Context) {
    let Some(program) = effect_program(context, RULE) else {
        return;
    };
    let mut found = Vec::new();
    for node in program.subtree().filter(|node| node.is("ObjectExpression")) {
        if let Some((property, tag)) = literal_tag(node).filter(|_| !is_match_pattern(node)) {
            found.push((property.start(), property.end(), message(&tag)));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
