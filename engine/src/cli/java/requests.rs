//! `java-requests`: several Java calls answered by one process. Each line of the request file is the JSON array of one
//! call's own arguments, as `java` takes them (sources or `--files`, `--out`, the class path and the compile's
//! options), with the settings of a request (`request::PER_REQUEST`) and `--rules`. The command line gives the
//! settings, the debug switches and `--custom-rules` for every request, and the `--rules` of a line that names none.
//! Every class path entry is listed and read once for all the requests that name it (see `types::index::entries`), and
//! dropped after the last request that names it. Each request runs on a worker pool of its own, so nothing a request's
//! workers kept on their threads reaches the next one, except the copies of the prepared XPath rules.
use super::super::args::{self, Args};
use super::{Call, analyze, call_argument, selected};
use crate::engine::request::{PER_REQUEST, Request};
use crate::engine::report;
use crate::java::types::index::entries;
use crate::java::types::project;
use std::collections::HashSet;
use std::io::Read;
use std::path::PathBuf;
use std::time::Instant;

const COMMAND: &str = "java-requests";

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(COMMAND, rest);
    let mut only: Option<Vec<String>> = None;
    let mut custom_paths = Vec::new();
    let mut requests: Option<String> = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--rules" => only.get_or_insert_with(Vec::new).extend(arguments.value("--rules").split(',').filter(|name| !name.is_empty()).map(String::from)),
            "--custom-rules" => custom_paths.push(PathBuf::from(arguments.value("--custom-rules"))),
            "--requests" => requests = Some(arguments.value("--requests")),
            _ => arguments.unknown(&argument),
        }
    }
    let requests = arguments.required(requests, "--requests");
    let calls = read_calls(&requests, only.as_ref(), &custom_paths);
    let format = report::Format::given();
    entries::keep();
    let named: Vec<HashSet<PathBuf>> = calls.iter().map(|(call, _)| named_entries(call)).collect();
    let started = Instant::now();
    for (at, (call, only)) in calls.iter().enumerate() {
        let begun = Instant::now();
        let pool = rayon::ThreadPoolBuilder::new().stack_size(crate::engine::guard::STACK).build();
        let pool = pool.unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: no worker threads: {problem}")));
        let (files, findings) = pool.install(|| analyze(call, only.as_deref(), format));
        drop(pool);
        entries::retain(&named[at + 1..].iter().flatten().cloned().collect());
        crate::release_freed_memory();
        let answer = serde_json::json!({
            "request": at + 1,
            "out": call.out,
            "files": files,
            "findings": findings,
            "ms": begun.elapsed().as_millis() as u64,
            "peakMb": peak_mb(),
        });
        println!("{answer}");
    }
    let (listed, reused, dropped, kept) = entries::totals();
    eprintln!(
        "{COMMAND}: {} requests in {:.0} ms; entries listed {listed}, reused {reused}, dropped {dropped}, kept {kept}; peak {} MB",
        calls.len(), started.elapsed().as_secs_f64() * 1e3, peak_mb().map_or_else(|| "unknown".into(), |peak| peak.to_string())
    );
}

/// The calls of the request file (`-`: standard input) with the rule ids each one selects, each line read and checked
/// before the first one runs.
fn read_calls(path: &str, rules: Option<&Vec<String>>, custom_paths: &[PathBuf]) -> Vec<(Call, Option<Vec<String>>)> {
    let text = match path {
        "-" => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text).unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: cannot read the requests: {problem}")));
            text
        }
        _ => args::read(path),
    };
    let lines = text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty());
    let base = Request::from_settings();
    let calls = lines.map(|(at, line)| call_of(at + 1, line, base.clone()));
    let selecting = |(mut call, line_rules): (Call, Option<Vec<String>>)| {
        let only = selected(line_rules.or_else(|| rules.cloned()), custom_paths, call.custom_root.as_deref(), &mut call.options.request);
        (call, only)
    };
    calls.map(selecting).collect()
}

fn call_of(number: usize, line: &str, request: Request) -> (Call, Option<Vec<String>>) {
    let words: Vec<String> = serde_json::from_str(line).unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: line {number} is no JSON array of arguments: {problem}")));
    let mut arguments = Args::new(COMMAND, &words);
    let mut call = Call::default();
    call.options.request = request;
    let mut rules: Option<Vec<String>> = None;
    while let Some(argument) = arguments.next() {
        if call_argument(&mut arguments, &argument, &mut call) {
            continue;
        }
        if argument == "--rules" {
            rules.get_or_insert_with(Vec::new).extend(arguments.value("--rules").split(',').filter(|name| !name.is_empty()).map(String::from));
            continue;
        }
        if let Some(flag) = PER_REQUEST.iter().find(|flag| **flag == argument) {
            let value = arguments.value(flag);
            call.options.request = std::mem::take(&mut call.options.request).with(flag, &value);
            continue;
        }
        if once(&argument) {
            args::fail(&format!("{COMMAND}: line {number}: {argument} goes on the command line, once for every request"));
        }
        call.roots.push(PathBuf::from(arguments.positional(argument)));
    }
    if !crate::java::settings::Settings::of(&call.options).audit_calls.is_empty() {
        args::fail(&format!("{COMMAND}: line {number}: --audit-calls runs as a java call of its own"));
    }
    if call.out.is_none() {
        args::fail(&format!("{COMMAND}: line {number}: --out is required"));
    }
    if let Some(list) = call.file_list.as_ref().filter(|list| !std::path::Path::new(list).is_file()) {
        args::fail(&format!("{COMMAND}: line {number}: cannot read {list}"));
    }
    if let Some(missing) = call.roots.iter().find(|root| call.file_list.is_none() && !root.exists()) {
        args::fail(&format!("{COMMAND}: line {number}: {} does not exist", missing.display()));
    }
    (call, rules)
}

/// The arguments that hold for the whole process: the custom rules, the settings that are not a request's and the
/// debug switches.
fn once(argument: &str) -> bool {
    let setting = crate::engine::settings::SETTINGS.iter().any(|setting| setting.flag == argument);
    setting || matches!(argument, "--custom-rules" | "--debug" | "--run" | "--dump")
}

/// The class path and module path entries a call names, as the entry store keeps them.
fn named_entries(call: &Call) -> HashSet<PathBuf> {
    let options = crate::java::settings::Settings::of(&call.options);
    let modules = project::module_entries(&options.module_path);
    modules.iter().chain(&options.classpath).map(|entry| entries::canonical(entry)).collect()
}

/// The most memory the process has held, in megabytes; known on Linux.
fn peak_mb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kilobytes| kilobytes / 1024)
}
