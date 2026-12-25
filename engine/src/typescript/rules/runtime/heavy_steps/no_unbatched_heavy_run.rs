//! `no-unbatched-heavy-run`: a whole, unbounded file list handed to one memory-heavy type-aware run. Ported from
//! `no-unbatched-heavy-run.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::child_heaps::child_calls::{
    argument_texts, child_call, child_start_calls, static_text,
};
use crate::typescript::rules::runtime::child_heaps::repeated_starts::starts_repeatedly;
use crate::typescript::rules::runtime::processes::arguments::list_sources::is_listing;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-unbatched-heavy-run";
const MESSAGE: &str = "This hands a whole file list that grows with the project to one type-aware run (tsc, tsgo, tsgolint, a --type-aware linter). Such a run builds one program over every file it gets, so its memory grows with the project (5.4 GB for 4,400 files). Split the list into bounded batches (for example 500 files, each with the files that change the global scope) and run once per batch. Splitting only to stay under the command line limit does not bound memory.";
const HEAVY_FLAGS: [&str; 3] = ["--type-aware", "--type-check", "--typecheck"];
const LIST_WORDS: [&str; 12] = [
    "findings",
    "results",
    "files",
    "rows",
    "entries",
    "items",
    "records",
    "issues",
    "diagnostics",
    "violations",
    "lines",
    "paths",
];

static HEAVY_COMMANDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[/\\])(?:tsc|tsgo|tsgolint|vue-tsc)(?:\.exe|\.cmd)?$").expect("pattern"));
static LAST_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[a-z0-9_])([A-Za-z][a-z]*)$").expect("pattern"));

/// `isListWord`: whether the last word of a name is a plural that stands for a list.
fn is_list_word(name: &str) -> bool {
    let last = LAST_WORD
        .captures(name)
        .and_then(|found| found.get(1))
        .map_or("", |word| word.as_str());
    LIST_WORDS.contains(&last.to_lowercase().as_str())
}

fn is_parameter<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    let Some(name) = node.name().filter(|_| node.is("Identifier")) else {
        return false;
    };
    env.first_def(node)
        .is_some_and(|definition| definition.kind == DefKind::Parameter)
        && is_list_word(&name)
}

fn whole_spread<'v>(env: Env<'_, '_, 'v>, args: Node<'v>) -> Option<Node<'v>> {
    args.list("elements").into_iter().flatten().find(|element| {
        element.is("SpreadElement")
            && element
                .node("argument")
                .is_some_and(|argument| is_parameter(env, argument) || is_listing(env, Some(argument)))
    })
}

fn is_heavy<'v>(env: Env<'_, '_, 'v>, command: Option<Node<'v>>, flags: &[String]) -> bool {
    HEAVY_COMMANDS.is_match(&static_text(env, command).unwrap_or_default())
        || flags.iter().any(|flag| HEAVY_FLAGS.contains(&flag.as_str()))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    for call in child_start_calls(view) {
        let child = child_call(env, call);
        let Some(args) = child.args else { continue };
        if !is_heavy(env, child.command, &argument_texts(env, args)) {
            continue;
        }
        if let Some(spread) = whole_spread(env, args).filter(|_| !starts_repeatedly(env, call)) {
            found.push(spread);
        }
    }
    for spread in found {
        context.report_range(RULE, spread.start(), Some(spread.end()), MESSAGE.to_string());
    }
}
