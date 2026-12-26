//! `require-jvm-heap-goal`: JVMs started in a loop or pool with a heap ceiling and no heap goal. Ported from
//! `require-jvm-heap-goal.mts`.
use super::child_calls::{Patterns, child_call, child_start_calls, is_command, static_arguments};
use super::env::{EnvKeys, env_keys};
use super::repeated_starts::starts_repeatedly;
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::calls::option_lookup::static_text;
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "require-jvm-heap-goal";
const MESSAGE: &str = "This starts JVMs in a loop or pool with a heap ceiling (-Xmx or -XX:MaxRAMPercentage) but no goal that keeps the heap near its live data. A ceiling is not a size: with the default throughput goal each JVM grows its heap toward the ceiling instead of collecting, and does not give it back, so JVMs running at once together hold far more than their live data. Add -XX:GCTimeRatio=4 (or -XX:SoftMaxHeapSize with ZGC) next to the ceiling.";
const CEILINGS: [&str; 3] = ["-Xmx", "-XX:MaxRAMPercentage=", "-XX:MaxRAM="];
const GOALS: [&str; 3] = ["-XX:GCTimeRatio=", "-XX:SoftMaxHeapSize=", "-XX:MaxHeapFreeRatio="];
const OPTION_VARIABLES: [&str; 3] = ["JAVA_TOOL_OPTIONS", "JDK_JAVA_OPTIONS", "_JAVA_OPTIONS"];

static JAVA_COMMAND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[/\\])java(?:\.exe)?$").expect("pattern"));
static JAVA_NAMES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u)^java(?:Path|Bin|Binary|Exe|Executable|Command|Cmd)?$").expect("pattern"));

fn has_prefix(flags: &[String], prefixes: &[&str]) -> bool {
    flags
        .iter()
        .any(|flag| prefixes.iter().any(|prefix| flag.starts_with(prefix)))
}

fn option_flags<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>) -> Vec<String> {
    let EnvKeys::Keys(keys) = env_keys(env, options) else {
        return Vec::new();
    };
    let texts = OPTION_VARIABLES
        .iter()
        .map(|name| static_text(env, keys.get(*name).copied()).unwrap_or_default());
    texts
        .flat_map(|text| text.split(is_space).map(str::to_string).collect::<Vec<_>>())
        .collect()
}

fn misses_goal<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> bool {
    let child = child_call(env, call);
    let java = is_command(
        env,
        child.command,
        &Patterns {
            path: &JAVA_COMMAND,
            name: &JAVA_NAMES,
        },
    );
    let argument_flags = match child.args.filter(|_| java) {
        Some(args) => static_arguments(env, args),
        None => Some(Vec::new()),
    };
    let Some(argument_flags) = argument_flags else {
        return false;
    };
    let flags: Vec<String> = option_flags(env, child.options)
        .into_iter()
        .chain(argument_flags)
        .collect();
    has_prefix(&flags, &CEILINGS) && !has_prefix(&flags, &GOALS)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let found: Vec<Node> = child_start_calls(view)
        .into_iter()
        .filter(|call| misses_goal(env, *call) && starts_repeatedly(env, *call))
        .collect();
    for call in found {
        context.report_range(RULE, call.start(), Some(call.end()), MESSAGE.to_string());
    }
}
