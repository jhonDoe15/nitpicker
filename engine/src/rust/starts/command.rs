//! `rust-starts --files <list> --out <file>`: one finding for every call of the listed files that leaves work
//! running, and the same answers for the engine's own rules.
use super::Start;
use super::index::{self, Call, File, Function};
use super::summaries::{inherited, solve};
use crate::cli::args::{self, Args};
use crate::engine::report::{self, Reason};
use crate::engine::{self, Language};
use crate::rust::Rust;
use std::collections::HashMap;
use std::path::PathBuf;

pub const RULE: &str = "_LeftoverWork";

/// A call of a file that leaves work running.
pub struct Leftover {
    pub file: usize,
    pub line: usize,
    pub column: usize,
    pub start: Start,
}

fn read(path: &str, number: usize) -> Result<File, &'static str> {
    let file = engine::runner::parse(&PathBuf::from(path), &Rust).ok_or("cannot read")?;
    if !engine::guard::within_limit(&file.tree) {
        return Err(engine::guard::TOO_DEEP);
    }
    if Rust.broken(&file) {
        return Err("syntax error");
    }
    Ok(index::read(&file, number))
}

/// The leftover work of the files, and for each file that could not be read why.
pub fn model(paths: &[String]) -> (Vec<Leftover>, Vec<(usize, &'static str)>) {
    let mut files = Vec::new();
    let mut unread = Vec::new();
    for (number, path) in paths.iter().enumerate() {
        match read(path, number) {
            Ok(file) => files.push((number, file)),
            Err(reason) => unread.push((number, reason)),
        }
    }
    let mut functions: HashMap<&str, &Function> = HashMap::new();
    for (_, file) in &files {
        for function in &file.functions {
            functions.entry(&function.path).or_insert(function);
        }
    }
    let known = solve(&functions);
    let mut found = Vec::new();
    for (number, file) in &files {
        let inside = file.functions.iter().flat_map(|function| &function.calls);
        let mut calls: Vec<&Call> = inside.chain(&file.calls).collect();
        calls.sort_by_key(|call| (call.line, call.column));
        for call in calls {
            let starts = call
                .direct
                .clone()
                .into_iter()
                .chain(inherited(call, &functions, &known));
            found.extend(starts.map(|start| Leftover {
                file: *number,
                line: call.line,
                column: call.column,
                start,
            }));
        }
    }
    (found, unread)
}

fn message(start: &Start) -> String {
    let waited = if start.waited { " and keeps a handle on it" } else { "" };
    let path: Vec<String> = start.path.iter().map(|label| format!("`{label}`")).collect();
    format!(
        "Leaves work running ({}){waited}: {}.",
        start.via,
        path.join(", which calls ")
    )
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new("rust-starts", rest);
    let (mut list, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let (paths, shown): (Vec<String>, Vec<String>) = args::lines(&arguments.required(list, "--files"))
        .into_iter()
        .filter(|line| line.ends_with(".rs"))
        .map(|line| match line.split_once('\t') {
            Some((path, shown)) => (path.to_string(), shown.to_string()),
            None => (line.clone(), line),
        })
        .unzip();
    let (found, unread) = model(&paths);
    let findings = found.iter().map(|each| {
        let at = (each.line, each.column);
        report::finding(
            &shown[each.file],
            RULE,
            at,
            None,
            &message(&each.start),
            Default::default(),
        )
    });
    let mut hand_backs = report::HandBacks::default();
    for (number, reason) in unread {
        hand_backs.add(
            &shown[number],
            [RULE.to_string()],
            Reason::Unparsed,
            Some(reason.to_string()),
        );
    }
    let written = report::report("rust-starts", findings.collect(), hand_backs.list(), Default::default());
    args::emit(out.as_deref(), &serde_json::to_string(&written).expect("json"));
}
