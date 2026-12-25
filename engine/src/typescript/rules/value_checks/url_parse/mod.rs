//! `no-unhandled-url-parse`: `new URL(text)` and `decodeURI(Component)(text)` on runtime text outside a `try`, a
//! `URL.canParse` check or a percent test. Ported from `no-unhandled-url-parse.mts` and `handled-contexts.mts`.
mod forms;
mod handled;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::is_inside_try;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use forms::{
    is_can_parse, is_constant_text, is_decoder, is_encoded, is_module_base, is_safe_text, is_url_constructor, unwrapped,
};
use handled::{function_of, is_percent_test, is_promise_caught};
use oxc_span::Span;

const RULE: &str = "no-unhandled-url-parse";
const URL_MESSAGE: &str = "Parse this text with `URL.parse(text)` (null when it is not a URL), check `URL.canParse(text)` first, or build the URL in a `try` whose catch handles the failure. `new URL(text)` throws a TypeError on text that is not an absolute URL (no scheme, a bad host, `//` against a base), so one odd stored, user or header value turns this call into an error response. Constant text and a base are fine, and so are a `URL` value, an already parsed `.href`, `.url` or `.origin`, and `new URL(path, import.meta.url)`.";
const DECODE_MESSAGE: &str = "Handle the failure of this decode: `decodeURIComponent(text)` and `decodeURI(text)` throw `URIError: URI malformed` on a `%` that does not start a valid escape (`100%.png`, a stray `%` in a cookie, query value or path), so one odd request or file crashes the middleware or fails the build. Wrap the call in a `try` with a `catch` that keeps the raw text or answers 400, or call a helper that does (`safeDecode`, `tryDecode`). Constant text and text built by `encodeURIComponent` in the same call are fine.";

struct Guard<'v> {
    text: String,
    scope: Option<Node<'v>>,
}

fn is_unhandled_parse<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let arguments = node.list("arguments");
    let argument = arguments.first().copied().flatten();
    let base = arguments.get(1).copied().flatten();
    node.node("callee").is_some_and(is_url_constructor)
        && argument.is_some_and(|argument| !argument.is("SpreadElement"))
        && !is_module_base(scopes, base)
        && !(argument.is_some_and(|argument| is_safe_text(scopes, argument))
            && base.is_none_or(|base| is_safe_text(scopes, base)))
        && !is_inside_try(node)
}

fn is_unhandled_decode<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let argument = node.list("arguments").first().copied().flatten();
    is_decoder(node)
        && argument.is_some_and(|argument| {
            !argument.is("SpreadElement")
                && !is_constant_text(scopes, argument)
                && !is_encoded(argument)
                && !is_inside_try(node)
                && !is_promise_caught(node)
        })
}

fn is_guarded(text_of: &dyn Fn(Node) -> String, candidate: (Node, Node), guards: &[Guard]) -> bool {
    let text = text_of(unwrapped(candidate.1));
    guards.iter().any(|guard| {
        guard.text == text
            && guard
                .scope
                .is_some_and(|scope| scope == candidate.0 || candidate.0.ancestors().any(|ancestor| ancestor == scope))
    })
}

pub fn no_unhandled_url_parse(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text_of = |node: Node| context.text(Span::new(node.start(), node.end())).to_string();
    let mut candidates = Vec::new();
    let mut decodes = Vec::new();
    let mut guards = Vec::new();
    let mut percent_guards = Vec::new();
    for node in view.nodes() {
        let argument = node.list("arguments").first().copied().flatten();
        if node.is("NewExpression") {
            if let Some(argument) = argument.filter(|_| is_unhandled_parse(scopes, node)) {
                candidates.push((node, argument));
            }
        } else if node.is("CallExpression") {
            if let Some(argument) = argument.filter(|_| is_unhandled_decode(scopes, node)) {
                decodes.push((node, argument));
            }
            let parse_guard = is_can_parse(node);
            if let Some(argument) = argument.filter(|_| parse_guard || is_percent_test(node)) {
                let guard = Guard {
                    text: text_of(unwrapped(argument)),
                    scope: function_of(node),
                };
                if parse_guard {
                    guards.push(guard);
                } else {
                    percent_guards.push(guard);
                }
            }
        }
    }
    let mut found = Vec::new();
    found.extend(
        candidates
            .into_iter()
            .filter(|candidate| !is_guarded(&text_of, *candidate, &guards))
            .map(|(node, _)| (node, URL_MESSAGE)),
    );
    found.extend(
        decodes
            .into_iter()
            .filter(|candidate| !is_guarded(&text_of, *candidate, &percent_guards))
            .map(|(node, _)| (node, DECODE_MESSAGE)),
    );
    let ranges: Vec<(u32, u32, &str)> = found
        .into_iter()
        .map(|(node, message)| (node.start(), node.end(), message))
        .collect();
    for (start, end, message) in ranges {
        context.report_range(RULE, start, Some(end), message.to_string());
    }
}
