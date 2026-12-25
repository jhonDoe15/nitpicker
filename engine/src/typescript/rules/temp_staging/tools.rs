//! `resolving-tools`: whether a spawned command runs a tool that resolves modules from its working folder
//! (`tsc`, `eslint`, `node`, bundlers, test runners), directly or through `npx`.
use super::resolve_from;
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::support::nodes::callee_name;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;
use regex::Regex;
use std::sync::LazyLock;

const RESOLVING_TOOLS: [&str; 11] = [
    "tsc", "eslint", "oxlint", "tsgolint", "node", "vite", "webpack", "rollup", "esbuild", "jest", "vitest",
];
const SHELL_CALLS: [&str; 2] = ["exec", "execSync"];

static EXTENSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:cmd|exe|js|mjs|cjs|bat)$").expect("pattern"));

fn program_name(text: &str) -> String {
    let base = text.rsplit(['\\', '/']).next().unwrap_or(text);
    EXTENSION.replace(base, "").into_owned()
}

fn string_of(scopes: &Scopes, node: Option<Node>) -> Option<String> {
    string_value(resolve_from(scopes, node, 0))
}

fn first_argument(scopes: &Scopes, node: Option<Node>) -> Option<String> {
    let value = resolve_from(scopes, node, 0).filter(|value| value.is("ArrayExpression"))?;
    string_of(scopes, value.list("elements").first().copied().flatten())
}

/// `text.trim().split(/\s+/u)`.
fn words(text: &str) -> Vec<&str> {
    let trimmed = text.trim_matches(is_space);
    trimmed
        .split(is_space)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .chain(trimmed.is_empty().then_some(""))
        .collect()
}

/// `runsResolvingTool`: the command (or the program `npx` runs) is a tool that resolves modules.
pub fn runs_resolving_tool(scopes: &Scopes, call: Node) -> bool {
    let arguments = call.list("arguments");
    let Some(text) = string_of(scopes, arguments.first().copied().flatten()) else {
        return false;
    };
    let shell = call
        .node("callee")
        .and_then(callee_name)
        .is_some_and(|name| SHELL_CALLS.contains(&name.as_str()));
    let words: Vec<&str> = if shell { words(&text) } else { vec![text.as_str()] };
    let program = program_name(words[0]);
    if program != "npx" {
        return RESOLVING_TOOLS.contains(&program.as_str());
    }
    let next = words
        .get(1)
        .map(|word| word.to_string())
        .or_else(|| first_argument(scopes, arguments.get(1).copied().flatten()));
    next.is_some_and(|next| RESOLVING_TOOLS.contains(&program_name(&next).as_str()))
}
