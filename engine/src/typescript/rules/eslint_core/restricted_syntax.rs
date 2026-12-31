//! `no-restricted-syntax`: each node an option's selector picks, reported with the option's message, as oxlint
//! calls the rule's visitor for it. Options with the same selector are one visitor key: the last message wins.
use super::Context;
use crate::typescript::rules::esquery::{Selector, Selectors};
use crate::typescript::rules::support::view::Node;
use rustc_hash::FxHashMap;
use serde_json::Value as Json;
use std::cell::RefCell;
use std::rc::Rc;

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

struct Visitors {
    selectors: Selectors,
    messages: Vec<String>,
}

/// The visitors of an options array, or `None` when there is nothing to run. A project gives most of its files the same
/// few arrays, so each is read once per thread.
fn parsed(options: &str) -> Option<Rc<Visitors>> {
    thread_local! {
        static KNOWN: RefCell<FxHashMap<String, Option<Rc<Visitors>>>> = RefCell::default();
    }
    if let Some(known) = KNOWN.with_borrow(|known| known.get(options).cloned()) {
        return known;
    }
    let read = || {
        let options: Vec<Json> = serde_json::from_str(options).ok()?;
        let selectors = visitors(&options).into_iter();
        let (list, messages): (Vec<Selector>, Vec<String>) = selectors
            .map(|(key, message)| Some((Selector::parse(&key)?, message)))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .unzip();
        (!list.is_empty()).then(|| {
            Rc::new(Visitors {
                selectors: Selectors::new(list),
                messages,
            })
        })
    };
    let found = read();
    KNOWN.with_borrow_mut(|known| known.insert(options.to_string(), found.clone()));
    found
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let Some(parsed) = context.setting("eslint/no-restricted-syntax.options").and_then(parsed) else {
        return;
    };
    let text = context.file.text;
    let mut found = Vec::new();
    let answered = parsed.selectors.each_match(view.program(), &mut |node, at| {
        found.push((span(node, text), &parsed.messages[at]));
    });
    if answered.is_err() {
        context.leave_to_javascript("a selector's regular expression is beyond the engine's matcher");
        return;
    }
    for ((start, end), message) in found {
        context.report_range(RULE, start, Some(end), message.clone());
    }
}

/// The node's range in oxlint's tree: its program starts at the first statement and ends at the end of the file, and
/// an optional parameter's name starts after its decorators.
fn span(node: Node, text: &str) -> (u32, u32) {
    let end = text.len() as u32;
    if node.is("Program") {
        return (node.nodes("body").first().map_or(end, Node::start), end);
    }
    let last_decorator = node.nodes("decorators").last().map(Node::end);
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
