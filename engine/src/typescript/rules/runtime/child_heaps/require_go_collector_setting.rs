//! `require-go-collector-setting`: a long-running Go-built server or checker started without `GOGC` or
//! `GOMEMLIMIT`. Ported from `require-go-collector-setting.mts`.
use super::child_calls::{Patterns, argument_texts, child_call, child_start_calls, is_command};
use super::env::{EnvKeys, env_keys};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::calls::option_lookup::static_text;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "require-go-collector-setting";
const MESSAGE: &str = "This starts a Go-built server or checker (tsgo, the TypeScript 7 API server, tsgolint, gopls) without GOGC or GOMEMLIMIT in its environment. With Go's default GOGC=100 the heap grows to twice its live size before each collection, which is gigabytes for a server that keeps a whole program in memory. Pass `env: { ...process.env, GOGC: process.env.GOGC ?? '50' }` (or a GOMEMLIMIT).";
const SHORT_RUNS: [&str; 6] = ["--version", "-v", "--help", "-h", "version", "help"];
const COLLECTOR_KEYS: [&str; 2] = ["GOGC", "GOMEMLIMIT"];

static GO_TOOLS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[/\\])(?:tsgo|tsgolint|gopls)(?:\.exe)?$|@typescript/native-preview").expect("pattern")
});
static GO_NAMES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i-u)^(?:tsgo|tsgolint|gopls)(?:Path|Bin|Binary|Exe|Executable|Command)?$").expect("pattern")
});
static TSC_PATHS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[/\\])tsc(?:\.exe)?$").expect("pattern"));

fn starts_go_server<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> bool {
    let child = child_call(env, call);
    let texts = child.args.map_or_default(|args| argument_texts(env, args));
    if texts.iter().any(|text| SHORT_RUNS.contains(&text.as_str())) {
        return false;
    }
    let literal = static_text(env, child.command);
    let api_server = texts.iter().any(|text| text == "--api")
        && literal.as_deref().is_none_or(|literal| TSC_PATHS.is_match(literal));
    is_command(
        env,
        child.command,
        &Patterns {
            path: &GO_TOOLS,
            name: &GO_NAMES,
        },
    ) || api_server
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    for call in child_start_calls(view) {
        if !starts_go_server(env, call) {
            continue;
        }
        let missing = match env_keys(env, child_call(env, call).options) {
            EnvKeys::Unknown => false,
            EnvKeys::Keys(keys) => !COLLECTOR_KEYS.iter().any(|key| keys.contains_key(*key)),
        };
        if missing {
            found.push(call);
        }
    }
    for call in found {
        context.report_range(RULE, call.start(), Some(call.end()), MESSAGE.to_string());
    }
}
