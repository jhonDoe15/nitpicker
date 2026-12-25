//! `no-keyword-regex-over-source`: a regular expression that names a keyword of a programming language, matched over
//! raw source text, when the function (or the file) never strips comments and strings first.
mod views;

use crate::typescript::rules::Context;
use crate::typescript::rules::handlers::walk::enclosing_function;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::view::Node;
use views::{has_keyword, holds_source_text, regex_pattern, skips_comments_in};

const RULE: &str = "no-keyword-regex-over-source";
const MESSAGE: &str = "This matches a keyword of a programming language with a regular expression over raw source text, so comments, strings and text blocks match as well (\"in this case\" matches case). Use a parser or a tokenizer, or strip comments and strings first (and add a call such as stripComments to this function).";
const TEXT_METHODS: [&str; 6] = ["match", "matchAll", "replace", "replaceAll", "split", "search"];
const REGEX_METHODS: [&str; 2] = ["test", "exec"];

/// `textAndRegex`: which side holds the text and which the pattern.
fn text_and_regex<'v>(method: &str, object: Node<'v>, first: Option<Node<'v>>) -> Option<(Node<'v>, Option<Node<'v>>)> {
    if TEXT_METHODS.contains(&method) {
        return Some((object, first));
    }
    REGEX_METHODS
        .contains(&method)
        .then(|| (first.unwrap_or(object), Some(object)))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(callee) = node
            .node("callee")
            .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
        else {
            continue;
        };
        let method = name_of(callee.node("property")).unwrap_or_else(|| "undefined".to_string());
        let first = node.list("arguments").first().copied().flatten();
        let Some(object) = callee.node("object") else { continue };
        let Some((text, Some(regex))) = text_and_regex(&method, object, first) else {
            continue;
        };
        if first.is_none() {
            continue;
        }
        let keyword = regex_pattern(scopes, regex).is_some_and(|pattern| has_keyword(&pattern));
        if keyword
            && holds_source_text(scopes, view.program(), text)
            && !skips_comments_in(enclosing_function(node).unwrap_or(view.program()))
        {
            found.push((node.start(), node.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
