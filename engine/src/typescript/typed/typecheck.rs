//! The diff type check of one tsconfig on the run's shared compiler server (`typescript-typed-serve`), so the
//! check holds no compiler of its own beside the run's. The answer carries the compiler's diagnostics as the
//! compiler sends them; the caller turns them into findings exactly as it does with a compiler of its own, and
//! opens one when the server gives no answer.
use super::serve::{self, Answer, Kept};
use crate::typescript::types::server::{Project, Server};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Instant;

/// The `command` of a served type check.
pub const COMMAND: &str = "typescript-typecheck";

/// The checker's questions after the program's own diagnostics, in the order a compiler of the caller's own asks.
const CHECKED: [&str; 4] = ["getSyntacticDiagnostics", "getGlobalDiagnostics", "getBindDiagnostics", "getSemanticDiagnostics"];

struct Call {
    compiler: PathBuf,
    project: String,
    scoped: Option<String>,
}

fn parse(args: &[String]) -> Result<Call, String> {
    let (mut compiler, mut project, mut scoped) = (None, None, None);
    let mut values = args.iter();
    while let Some(name) = values.next() {
        let value = values.next().cloned().ok_or_else(|| format!("{name} needs a value"))?;
        match name.as_str() {
            "--compiler" => compiler = Some(PathBuf::from(value)),
            "--project" => project = Some(compiler_path(&value)),
            "--scoped" => scoped = Some(compiler_path(&value)),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    match (compiler, project) {
        (Some(compiler), Some(project)) => Ok(Call { compiler, project, scoped }),
        _ => Err("a served typescript-typecheck call needs --compiler and --project".to_string()),
    }
}

/// The diagnostics of an answer: none for `null`, as a compiler of the caller's own reads it, and an error for
/// anything else that is not a list, so the caller checks with a compiler of its own.
fn listed(method: &str, answer: Value) -> Result<Vec<Value>, String> {
    match answer {
        Value::Array(items) => Ok(items),
        Value::Null => Ok(Vec::new()),
        other => Err(format!("{method} answered {other}, not a list")),
    }
}

/// The tsconfig as the compiler names its project: absolute, with forward slashes.
fn compiler_path(tsconfig: &str) -> String {
    std::path::absolute(tsconfig).ok().and_then(|path| path.to_str().map(String::from)).unwrap_or_else(|| tsconfig.to_string()).replace('\\', "/")
}

fn asked(server: &mut Server, project: &Project, method: &str) -> Result<Vec<Value>, String> {
    listed(method, server.raw(project, method, json!({}))?)
}

fn emits_declarations(project: &Project) -> bool {
    project.options["declaration"] == json!(true) || project.options["composite"] == json!(true)
}

/// The program's files and those of the scoped tsconfig, which is opened after the checked project is done.
fn files(server: &mut Server, (project, tsconfig): (&Project, &str), scoped: Option<&str>) -> Result<Value, String> {
    let complete = server.source_file_names(project, tsconfig)?;
    let Some(scoped) = scoped else {
        return Ok(Value::Null);
    };
    let narrowed = server.open(scoped)?;
    let names = server.source_file_names(&narrowed, scoped)?;
    Ok(json!({ "complete": complete, "scoped": names }))
}

fn checked(server: &mut Server, call: &Call) -> Result<Value, String> {
    let project = server.open(&call.project)?;
    let config_errors = asked(server, &project, "getConfigFileParsingDiagnostics")?;
    let program = asked(server, &project, "getProgramDiagnostics")?;
    let declarations = emits_declarations(&project).then_some("getDeclarationDiagnostics");
    let mut diagnostics = Vec::new();
    for method in CHECKED.into_iter().chain(declarations) {
        diagnostics.extend(asked(server, &project, method)?);
    }
    let files = files(server, (&project, &call.project), call.scoped.as_deref())?;
    let root_files = project.root_files.ok_or_else(|| format!("{} came back without its root files", call.project))?;
    Ok(json!({ "rootFiles": root_files, "configErrors": config_errors, "program": program, "diagnostics": diagnostics, "files": files }))
}

/// Type checks a forwarded tsconfig on the kept server, which is kept again afterwards when the check went through
/// and the server is still usable: a check that failed part way may leave files parsed that it never recorded. The
/// checked program, which then holds every file's types, is closed first, so the next call's program is not built
/// while it is still resident.
pub fn answer(args: &[String], kept: &mut Option<Kept>) -> Answer {
    let started = Instant::now();
    let call = match parse(args) {
        Ok(call) => call,
        Err(error) => return Answer::failed(serve::BAD_REQUEST, error),
    };
    let (mut server, version) = match serve::server_for(&call.compiler, &call.project, kept) {
        Ok(started) => started,
        Err(error) => return Answer::failed(serve::TYPES_UNAVAILABLE, format!("types unavailable: {error}")),
    };
    let result = checked(&mut server, &call);
    if server.close().is_ok() && server.channel.is_usable() && result.is_ok() {
        *kept = Some(Kept::new(&call.compiler, version, server));
    }
    match result {
        Ok(result) => {
            let count = result["diagnostics"].as_array().map_or(0, Vec::len);
            let stderr = format!("type check: {count} diagnostics; {:.0} ms", started.elapsed().as_secs_f64() * 1e3);
            Answer { status: 0, stderr, report: None, findings: Some(result), id: None }
        }
        Err(error) => Answer::failed(serve::TYPES_UNAVAILABLE, format!("types unavailable: {error}")),
    }
}

#[cfg(test)]
#[path = "typecheck_tests.rs"]
mod tests;
