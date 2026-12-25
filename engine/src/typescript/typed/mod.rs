//! Checks that need the compiler's types: the engine walks its own tree and asks the API server in batches.
//! All checks of a run share one session, so the project is loaded once.
pub mod design;
pub mod plan;
pub mod public_contracts;
pub mod replay;
pub mod report_types;
pub mod serve;
pub mod sources;
mod ambient;
mod global_types;
pub mod typecheck;
pub mod unused_api;

use crate::typescript::types::session::Session;
use serde_json::{Value, json};
use sources::Sources;
use std::path::Path;
use std::time::Instant;

pub const CHECKS: &[&str] = &["public-contracts", "unused-api", "design", "report-types"];

#[derive(Default)]
pub struct Options {
    /// Ask about every member read, not only those named like something a check looks for.
    pub all_reads: bool,
    /// What the caller knows that a check needs, as a JSON file per check name.
    pub inputs: std::collections::HashMap<String, String>,
}

fn read_input<T: serde::de::DeserializeOwned>(path: &str) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    serde_json::from_str(&text).map_err(|error| format!("cannot read {path}: {error}"))
}

fn run_check(name: &str, session: &mut Session, sources: &Sources, options: &Options) -> Result<Value, String> {
    match name {
        "public-contracts" => {
            let input: public_contracts::Input = match options.inputs.get(name) {
                Some(path) => read_input(path)?,
                None => public_contracts::Input::default(),
            };
            let (findings, counts) = public_contracts::check(session, sources, &input, options.all_reads)?;
            Ok(json!({ "findings": findings, "counts": counts }))
        }
        "unused-api" => {
            let path = options.inputs.get(name).ok_or("the unused-api check needs --input unused-api=<file>")?;
            let input: unused_api::Input = read_input(path)?;
            let registry = unused_api::check(session, &input)?;
            serde_json::to_value(&registry).map_err(|error| error.to_string())
        }
        "design" => {
            let path = options.inputs.get(name).ok_or("the design check needs --input design=<file>")?;
            let input: design::Input = read_input(path)?;
            design::check(session, &input)
        }
        "report-types" => {
            let path = options.inputs.get(name).ok_or("the report-types check needs --input report-types=<file>")?;
            let input: report_types::Input = read_input(path)?;
            Ok(report_types::check(session, &input))
        }
        other => Err(format!("unknown check {other}")),
    }
}

/// One line per node of every production file, as the engine reads the compiler's tree: for comparing the
/// reader with the compiler package's own.
pub fn dump_trees(compiler: &Path, tsconfig: &str) -> Result<String, String> {
    use crate::typescript::types::nodes::NODE_LIST;
    use crate::typescript::types::tables::shape::child_properties;
    use std::fmt::Write;
    let mut session = Session::open(compiler, tsconfig)?;
    let sources = Sources::of(&session);
    let mut out = String::new();
    for path in &sources.files {
        let table = session.table(path)?;
        writeln!(out, "# {path}").unwrap();
        for index in 1..table.count() {
            let kind = table.kind(index);
            let documentation = std::iter::successors(Some(index), |node| table.parent(*node)).any(|node| table.kind(node) == crate::typescript::types::tables::kind::JS_DOC);
            if kind == NODE_LIST || documentation {
                continue;
            }
            write!(out, "{index} {kind} {} {} {}", table.pos(index), table.end(index), table.start(index)).unwrap();
            if let Some(text) = table.text(index).filter(|_| index != 1) {
                write!(out, " {}", serde_json::to_string(&*text).expect("json")).unwrap();
            }
            for name in child_properties(kind) {
                if let Some(child) = table.child(index, name) {
                    write!(out, " {name}={child}").unwrap();
                } else if table.has_list(index, name) {
                    let listed: Vec<String> = table.listed(index, name).iter().map(u32::to_string).collect();
                    write!(out, " {name}=[{}]", listed.join(",")).unwrap();
                }
            }
            let children: Vec<String> = table.children(index).map(|child| child.to_string()).collect();
            writeln!(out, " | {} | {}", children.join(","), table.parent(index).unwrap_or(0)).unwrap();
        }
        session.release_table(path);
    }
    Ok(out)
}

/// The checks that ask only about the package's own files, and for `unused-api` about who uses them.
const OWN_FILES: &[&str] = &["unused-api", "design"];

/// The config to open for these checks: the project's own, or one without the files of other packages that cannot
/// change an answer.
pub fn opened_config(tsconfig: &str, checks: &[String], options: &Options) -> String {
    let narrowed = || {
        if !checks.iter().all(|check| OWN_FILES.contains(&check.as_str())) {
            return None;
        }
        let input: Option<unused_api::Input> = match checks.iter().any(|check| check == "unused-api") {
            true => Some(read_input(options.inputs.get("unused-api")?).ok()?),
            false => None,
        };
        unused_api::narrow::narrowed(tsconfig, input.as_ref())
    };
    narrowed().unwrap_or_else(|| tsconfig.to_string())
}

/// Runs the named checks against one session. An error means the compiler's types are not available here.
pub fn run(compiler: &Path, tsconfig: &str, checks: &[String], options: &Options) -> Result<Value, String> {
    let mut session = Session::open(compiler, &opened_config(tsconfig, checks, options))?;
    run_on(&mut session, tsconfig, checks, options)
}

/// Runs the named checks against a session that is open already.
pub fn run_on(session: &mut Session, tsconfig: &str, checks: &[String], options: &Options) -> Result<Value, String> {
    let sources = Sources::of(session);
    let mut results = serde_json::Map::new();
    for name in checks {
        let started = Instant::now();
        let before = session.counts();
        let mut result = run_check(name, session, &sources, options)?;
        let after = session.counts();
        result["ms"] = json!(started.elapsed().as_millis());
        result["waiting_on_compiler_ms"] = json!(after.waiting_on_compiler_ms - before.waiting_on_compiler_ms);
        result["requests"] = json!(after.requests - before.requests);
        results.insert(name.clone(), result);
    }
    let body = json!({
        "compiler": session.version,
        "project": tsconfig,
        "sourceRoot": session.root,
        "session": session.counts(),
        "checks": results,
    });
    Ok(crate::engine::report::facts("typescript-typed", Vec::new(), body))
}
