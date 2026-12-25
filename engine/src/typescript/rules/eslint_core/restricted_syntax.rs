//! `no-restricted-syntax`: each node an option's selector picks, reported with the option's message, as oxlint
//! calls the rule's visitor for it. Options with the same selector are one visitor key: the last message wins.
use super::Context;
use crate::typescript::rules::esquery::{Selector, walk};
use crate::typescript::rules::support::view::Node;
use serde_json::Value as Json;

const RULE: &str = "eslint/no-restricted-syntax";

fn visitors(options: &[Json]) -> Vec<(String, String)> {
    let mut keyed: Vec<(String, String)> = Vec::new();
    for option in options {
        let (selector, message) = match option {
            Json::String(selector) => (selector.clone(), None),
            Json::Object(fields) => {
                let selector = fields
                    .get("selector")
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .to_string();
                let message = fields
                    .get("message")
                    .and_then(Json::as_str)
                    .filter(|text| !text.is_empty())
                    .map(str::to_string);
                (selector, message)
            }
            _ => continue,
        };
        let message = message.unwrap_or_else(|| format!("Using '{selector}' is not allowed."));
        match keyed.iter_mut().find(|(key, _)| *key == selector) {
            Some(entry) => entry.1 = message,
            None => keyed.push((selector, message)),
        }
    }
    keyed
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let Some(options) = super::options(context, RULE) else {
        return;
    };
    let mut parsed = Vec::new();
    for (key, message) in visitors(&options) {
        let Some(selector) = Selector::parse(&key) else { return };
        parsed.push((selector, message));
    }
    if parsed.is_empty() {
        return;
    }
    let text = context.file.text;
    let mut found = Vec::new();
    let mut unanswered = false;
    walk(view.program(), &mut |node, ancestors| {
        for (selector, message) in &parsed {
            match selector.matches(node, ancestors) {
                Ok(true) => found.push((span(node, text), message.clone())),
                Ok(false) => {}
                Err(_) => unanswered = true,
            }
        }
    });
    if unanswered {
        context.leave_to_javascript("a selector's regular expression is beyond the engine's matcher");
        return;
    }
    for ((start, end), message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}

/// The node's range in oxlint's tree: its program starts at the first statement and ends at the end of the file, and
/// an optional parameter's name starts after its decorators.
fn span(node: Node, text: &str) -> (u32, u32) {
    let end = text.len() as u32;
    if node.is("Program") {
        return (node.nodes("body").first().map_or(end, |first| first.start()), end);
    }
    let last_decorator = node.nodes("decorators").last().map(|decorator| decorator.end());
    match last_decorator {
        Some(after) if node.is("Identifier") && node.flag("optional") && after > node.start() => {
            (after + skipped(&text[after as usize..]) as u32, node.end())
        }
        _ => (node.start(), node.end()),
    }
}

/// The bytes of white space and comments at the start of `text`.
fn skipped(text: &str) -> usize {
    let mut rest = text;
    loop {
        let trimmed = rest.trim_start();
        rest = if let Some(line) = trimmed.strip_prefix("//") {
            line.find(['\n', '\r', '\u{2028}', '\u{2029}'])
                .map_or("", |at| &line[at..])
        } else if let Some(block) = trimmed.strip_prefix("/*") {
            block.find("*/").map_or("", |at| &block[at + 2..])
        } else {
            return text.len() - trimmed.len();
        };
    }
}
