//! `no-constant-lookup-in-loop`: the same element looked up, or the same URL parsed, by constants on every pass of a
//! loop. Ported from `no-constant-lookup-in-loop.mts`.
use super::constant_arguments;
use super::dom::{is_document_lookup, leaves_page_alone};
use super::urls::is_constant_url_read;
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::innermost_repeat;
use crate::typescript::rules::repeated_work::text_of;

const RULE: &str = "no-constant-lookup-in-loop";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for node in view
        .nodes()
        .filter(|node| node.is("CallExpression") || node.is("NewExpression"))
    {
        let arguments = node.list("arguments");
        if arguments.is_empty() || !constant_arguments(scopes, node) {
            continue;
        }
        let Some(repeat) = innermost_repeat(node) else { continue };
        let first = arguments[0].map_or("", |argument| text_of(text, argument));
        if is_document_lookup(scopes, node) && leaves_page_alone(scopes, repeat.node) {
            let callee = node.node("callee").map_or("", |callee| text_of(text, callee));
            let message = format!(
                "`{callee}({first})` looks up the same element on every pass of this loop or callback: its arguments are constants and \
                 nothing in the loop changes the page. Look it up once before the loop and reuse the element."
            );
            found.push((node, message));
        } else if is_constant_url_read(scopes, node) {
            let message = format!(
                "`new URL({first})` parses the same constant URL on every pass of this loop or callback, and only its parts are read. \
                 Parse it once at module scope or before the loop and read the parts from that object."
            );
            found.push((node, message));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
