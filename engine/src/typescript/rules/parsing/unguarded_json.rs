//! `no-unguarded-json-parse`: `JSON.parse` of file, storage or message text outside a `try` with a `catch`. Ported
//! from `no-unguarded-json-parse.mts`.
use super::guarded_callers::is_guarded_by_callers;
use super::stored_text::is_stored_text;
use std::path::Path;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use oxc_span::Span;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-unguarded-json-parse";
const MESSAGE: &str = "This `JSON.parse` reads a file, web storage, a response body or a message, and a truncated write or an older value throws a SyntaxError nothing here handles. Parse inside `try { ... } catch { ... }` that returns a failure result or a default, then validate.";
const TOOLING_FOLDERS: [&str; 18] = [
    "scripts?", "bin", "tools?", "\\.github", "\\.agents", "e2e", "fixtures?", "__mocks__", "test-utils", "test-support", "testing", "templates?", "examples?", "astro-docs", "benchmarks", "docker", "playground", "vendor",
];

/// Files the rule leaves alone: tooling, examples and generated bundles.
static TOOLING_FILES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!("(?i)(^|/)({})/|package-?json|\\.config\\.[cm]?[jt]s$|\\.min\\.[cm]?js$", TOOLING_FOLDERS.join("|"))).expect("pattern")
});

/// `isInsideTry`: whether a `try` with a `catch` clause holds the node in its block, inside the node's own function.
fn is_inside_try(node: Node) -> bool {
    let scope = node.ancestors().find(|ancestor| ancestor.is("FunctionDeclaration") || ancestor.is("FunctionExpression"));
    node.ancestors().any(|ancestor| {
        ancestor.is("TryStatement")
            && ancestor.node("handler").is_some()
            && ancestor.node("block").is_some_and(|block| block.contains(node))
            && scope.is_none_or(|scope| scope.contains(ancestor))
    })
}

fn is_handled(node: Node) -> bool {
    is_inside_try(node)
        || node.ancestors().any(|ancestor| {
            let callee = ancestor.node("callee").filter(|callee| ancestor.is("CallExpression") && callee.is("MemberExpression"));
            callee.is_some_and(|callee| callee.node("property").and_then(|property| property.name()).as_deref() == Some("catch") && callee.node("object").is_some_and(|object| object.contains(node)))
        })
}

fn is_json_parse(callee: Node) -> bool {
    callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee.node("object").and_then(|object| object.name()).as_deref() == Some("JSON")
        && callee.node("property").and_then(|property| property.name()).as_deref() == Some("parse")
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    if TOOLING_FILES.is_match(context.display()) {
        return;
    }
    let text_of = |node: Node| context.text(Span::new(node.start(), node.end())).to_string();
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let argument = node.list("arguments").into_iter().next().flatten().filter(|argument| !argument.is("SpreadElement"));
        let parse = node.node("callee").is_some_and(is_json_parse);
        if parse && argument.is_some_and(|argument| is_stored_text(scopes, &text_of, argument)) && !is_handled(node) && !is_guarded_by_callers(scopes, view.program(), Path::new(context.file.path), node) {
            found.push((node.start(), node.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
