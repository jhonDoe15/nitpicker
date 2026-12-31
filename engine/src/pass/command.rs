//! `project-checks --steps <file> --out <file>`: the commands the file lists, one a line as a JSON array of its name and
//! arguments, answered in one run. Those that read their files one at a time share one pass over them; the others follow
//! one by one. The output says how each command ended, a line for each: `null` for one that answered, else its exit
//! status and what it said (`{"status", "line"}`). One that stops does not stop the others.
use super::Step;
use crate::cli::{Args, args::write, fail, help};
use crate::engine::stop::{Stop, family};
use crate::typescript;
use crate::typescript::support::each_file::step as each_file;
use serde_json::{Value, json};

const COMMAND: &str = "project-checks";

/// The step of a command that starts by reading its files one at a time, `None` for any other command.
pub fn step(command: &str, args: &[String]) -> Option<Box<dyn Step>> {
    Some(match command {
        "helpers" => crate::helpers::command::step(args),
        "ignored-falsy-value" => {
            typescript::ignored_falsy::prepare(args);
            each_file(args, typescript::ignored_falsy::check())
        }
        "no-imported-state-change" => each_file(args, typescript::imported_state::check()),
        "list-item-fetch" => each_file(args, typescript::row_fetches::check()),
        "lossy-json-type" => each_file(args, typescript::lossy_json::check()),
        "overwritten-merge" => each_file(args, typescript::overwritten::merges::check()),
        "overwritten-optional-spread" => each_file(args, typescript::overwritten::halves::check()),
        "rescanned-stream-text" => each_file(args, typescript::rescanned_stream::check()),
        "stale-prop-copy" => each_file(args, typescript::stale_copy::check()),
        "stated-values" => crate::stated::step(args),
        "typescript-functions" => typescript::functions::step(args),
        "typescript-runner" => typescript::runner::command::step(args),
        "unchanged-search-in-loop" => each_file(args, typescript::unchanged_search::check()),
        "unrounded-cents" => each_file(args, typescript::unrounded_cents::check()),
        _ => return None,
    })
}

fn listed(steps: &str) -> Vec<(&'static str, Vec<String>)> {
    let known = |line: &str| {
        let words: Vec<String> =
            serde_json::from_str(line).unwrap_or_else(|problem| fail(&format!("{COMMAND}: {steps}: {problem}")));
        let mut words = words.into_iter();
        let name = words.next().unwrap_or_default();
        let command = help::command(&name).unwrap_or_else(|| fail(&format!("{COMMAND}: unknown step {name:?}")));
        (command.name, words.collect())
    };
    crate::cli::args::read(steps).lines().map(known).collect()
}

/// A command of the list, before its files are read.
enum Planned {
    Step(Box<dyn Step>),
    Alone(&'static str, Vec<String>),
    Stopped(Stop),
}

fn planned((command, args): (&'static str, Vec<String>)) -> Planned {
    match family(|| step(command, &args)) {
        Ok(Some(step)) => Planned::Step(step),
        Ok(None) => Planned::Alone(command, args),
        Err(stop) => Planned::Stopped(stop),
    }
}

fn answered(planned: Planned) -> Value {
    let ended = match planned {
        Planned::Step(step) => family(|| step.finish()),
        Planned::Alone(command, args) => family(|| crate::run(command, &args)),
        Planned::Stopped(stop) => Err(stop),
    };
    ended.map_or_else(
        |Stop { status, line }| json!({ "status": status, "line": line }),
        |()| Value::Null,
    )
}

pub fn run(args: &[String]) {
    let mut arguments = Args::new(COMMAND, args);
    let (mut steps, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--steps" => steps = Some(arguments.value("--steps")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let out = arguments.required(out, "--out");
    let listed = listed(&arguments.required(steps, "--steps"));
    let rust = listed.iter().filter(|(command, _)| command.starts_with("rust")).count();
    let _parses = (rust > 0).then(crate::rust::crates::listed::keeping);
    let planned: Vec<Planned> = listed.into_iter().map(planned).collect();
    let reading = planned.iter().filter_map(|planned| match planned {
        Planned::Step(step) => Some(&**step),
        Planned::Alone(..) | Planned::Stopped(_) => None,
    });
    super::read(&reading.collect::<Vec<_>>());
    let ended: Vec<String> = planned.into_iter().map(|one| format!("{}\n", answered(one))).collect();
    write(&out, &ended.concat());
}
