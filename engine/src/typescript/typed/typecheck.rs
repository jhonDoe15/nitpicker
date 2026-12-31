//! The diff type check of one tsconfig on the run's shared compiler server (`typescript-typed-serve`), so the
//! check holds no compiler of its own beside the run's. The answer carries the compiler's diagnostics as the
//! compiler sends them; the caller turns them into findings exactly as it does with a compiler of its own, and
//! opens one when the server gives no answer.
use super::ambient::{self, Ambient, Opened};
use super::global_types;
use super::serve::{self, Answer, Kept};
use crate::typescript::types::server::{Project, Server};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The `command` of a served type check.
pub const COMMAND: &str = "typescript-typecheck";

const GLOBAL: &str = "getGlobalDiagnostics";
const SEMANTIC: &str = "getSemanticDiagnostics";
const DECLARATIONS: &str = "getDeclarationDiagnostics";
const CONFIG_ERRORS: &str = "getConfigFileParsingDiagnostics";

/// The checker's questions after the program's own diagnostics, in the order a compiler of the caller's own asks,
/// each with whether it asks about files, so that it can be narrowed to the files the caller reports.
const CHECKED: [(&str, bool); 3] = [
    ("getSyntacticDiagnostics", true),
    (GLOBAL, false),
    ("getBindDiagnostics", true),
];

pub(crate) struct Call {
    pub compiler: PathBuf,
    pub project: String,
    pub scoped: Option<String>,
    pub reported: Option<PathBuf>,
    pub ambient: Option<Ambient>,
}

pub(crate) fn parse(args: &[String]) -> Result<Call, String> {
    let (mut compiler, mut project, mut scoped, mut reported, mut ambient) = (None, None, None, None, None);
    let mut values = args.iter();
    while let Some(name) = values.next() {
        let value = values.next().cloned().ok_or_else(|| format!("{name} needs a value"))?;
        match name.as_str() {
            "--compiler" => compiler = Some(PathBuf::from(value)),
            "--project" => project = Some(compiler_path(&value)),
            "--scoped" => scoped = Some(compiler_path(&value)),
            "--reported" => reported = Some(PathBuf::from(value)),
            "--ambient" => ambient = Some(serde_json::from_str(&value).map_err(|error| format!("--ambient: {error}"))?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    match (compiler, project) {
        (Some(compiler), Some(project)) => Ok(Call {
            compiler,
            project,
            scoped,
            reported,
            ambient,
        }),
        _ => Err("a served typescript-typecheck call needs --compiler and --project".to_string()),
    }
}

type Answered = Result<Vec<Value>, String>;

/// The diagnostics of an answer: none for `null`, as a compiler of the caller's own reads it, and an error for
/// anything else that is not a list, so the caller checks with a compiler of its own.
fn listed(method: &str, answer: Value) -> Answered {
    match answer {
        Value::Array(items) => Ok(items),
        Value::Null => Ok(Vec::new()),
        other => Err(format!("{method} answered {other}, not a list")),
    }
}

/// The tsconfig as the compiler names its project: absolute, with forward slashes.
fn compiler_path(tsconfig: &str) -> String {
    std::path::absolute(tsconfig)
        .ok()
        .and_then(|path| path.to_str().map(String::from))
        .unwrap_or_else(|| tsconfig.to_string())
        .replace('\\', "/")
}

fn asked(server: &mut Server, project: &Project, method: &str) -> Answered {
    listed(method, server.raw(project, method, json!({}))?)
}

/// The per-file diagnostics of the files the caller can report, or of the whole program when it named no folder.
fn asked_of(server: &mut Server, project: &Project, method: &str, files: Option<&[String]>) -> Answered {
    match files {
        None => asked(server, project, method),
        Some([]) => Ok(Vec::new()),
        Some(files) => listed(method, server.raw(project, method, json!({ "files": files }))?),
    }
}

/// The program files whose diagnostics the caller can keep: JSON files, files that are not on disk and files in
/// the reported folder. The caller filters again, so this only has to keep every file it keeps.
fn reported_files(complete: &[String], folder: &Path) -> Vec<String> {
    let kept = |name: &&String| {
        let path = Path::new(name.as_str());
        name.ends_with(".json") || !path.exists() || (path.starts_with(folder) && path != folder)
    };
    complete.iter().filter(kept).cloned().collect()
}

pub(crate) fn emits_declarations(project: &Project) -> bool {
    project.options["declaration"] == json!(true) || project.options["composite"] == json!(true)
}

/// The program's files and those of the scoped tsconfig, which is opened after the checked project is done. The caller
/// tells with them which diagnostics to keep, so a check that found none names no scoped tsconfig here.
fn files(server: &mut Server, complete: &[String], scoped: Option<&str>) -> Result<Value, String> {
    let Some(scoped) = scoped else {
        return Ok(Value::Null);
    };
    let narrowed = server.open(scoped)?;
    let names = server.source_file_names(&narrowed)?;
    Ok(json!({ "complete": complete, "scoped": names }))
}

/// What the types of the reported files give away.
#[derive(Default)]
pub(crate) struct Found {
    pub semantic: Vec<Value>,
    /// What stops the compiler from writing the declarations of the files.
    pub declarations: Vec<Value>,
}

/// Asks the project's own checker about the files.
pub(crate) fn found(server: &mut Server, project: &Project, files: Option<&[String]>) -> Result<Found, String> {
    let semantic = asked_of(server, project, SEMANTIC, files)?;
    let declarations = if emits_declarations(project) {
        asked_of(server, project, DECLARATIONS, files)?
    } else {
        Vec::new()
    };
    Ok(Found { semantic, declarations })
}

struct Checked {
    config_errors: Vec<Value>,
    program: Vec<Value>,
    diagnostics: Vec<Value>,
    declarations: Vec<Value>,
}

impl Call {
    pub(crate) fn reported_of(&self, files: &[String]) -> Vec<String> {
        self.reported
            .as_deref()
            .map_or_else(|| files.to_vec(), |folder| reported_files(files, folder))
    }

    /// The answer of a check whose semantic diagnostics other compilers found.
    pub(crate) fn answered(
        &self,
        server: &mut Server,
        project: Project,
        files: &[String],
        found: Found,
    ) -> Result<Value, String> {
        let errors = asked(server, &project, CONFIG_ERRORS)?;
        let checked = diagnosed(server, self, (&project, files), errors, Some(found))?;
        written(server, self, (project, files), checked)
    }
}

fn diagnosed(
    server: &mut Server,
    call: &Call,
    (project, files): (&Project, &[String]),
    config_errors: Vec<Value>,
    known: Option<Found>,
) -> Result<Checked, String> {
    let program = asked(server, project, "getProgramDiagnostics")?;
    let reported = call.reported.as_deref().map(|folder| reported_files(files, folder));
    let globals = reported.is_none() || global_types::needed(&project.options, files);
    let mut diagnostics = Vec::new();
    for (method, per_file) in CHECKED.into_iter().filter(|(method, _)| globals || *method != GLOBAL) {
        let files = if per_file { reported.as_deref() } else { None };
        diagnostics.extend(asked_of(server, project, method, files)?);
    }
    let Found { semantic, declarations } = match known {
        Some(known) => known,
        None => found(server, project, reported.as_deref())?,
    };
    diagnostics.extend(semantic);
    Ok(Checked {
        config_errors,
        program,
        diagnostics,
        declarations,
    })
}

/// The check without the ambient files that change nothing in the package, or none when the caller did not name them,
/// or the answer could differ from the whole program's: the text of a config error names the config, and whether a
/// declaration can name a type depends on every file that is loaded.
fn narrowed(server: &mut Server, call: &Call) -> Result<Option<(Opened, Checked)>, String> {
    let Some(ambient) = call.ambient.as_ref().filter(|_| call.reported.is_some()) else {
        return Ok(None);
    };
    let Some(opened) = ambient::narrowed(server, &call.compiler, &call.project, ambient)? else {
        return Ok(None);
    };
    let errors = asked(server, &opened.project, CONFIG_ERRORS)?;
    if !errors.is_empty() {
        return Ok(None);
    }
    let checked = diagnosed(server, call, (&opened.project, &opened.files), errors, None)?;
    Ok(checked.declarations.is_empty().then_some((opened, checked)))
}

fn whole(server: &mut Server, call: &Call) -> Result<(Opened, Checked), String> {
    let project = server.open(&call.project)?;
    let files = server.source_file_names(&project)?;
    let opened = Opened { project, files };
    let errors = asked(server, &opened.project, CONFIG_ERRORS)?;
    let checked = diagnosed(server, call, (&opened.project, &opened.files), errors, None)?;
    Ok((opened, checked))
}

fn checked(server: &mut Server, call: &Call) -> Result<Value, String> {
    let (Opened { project, files }, checked) = match narrowed(server, call)? {
        Some(found) => found,
        None => whole(server, call)?,
    };
    written(server, call, (project, &files), checked)
}

fn written(
    server: &mut Server,
    call: &Call,
    (project, complete): (Project, &[String]),
    checked: Checked,
) -> Result<Value, String> {
    let Checked {
        config_errors,
        program,
        mut diagnostics,
        declarations,
    } = checked;
    diagnostics.extend(declarations);
    let found = !(config_errors.is_empty() && program.is_empty() && diagnostics.is_empty());
    let files = files(server, complete, call.scoped.as_deref().filter(|_| found))?;
    let root_files = project
        .root_files
        .ok_or_else(|| format!("{} came back without its root files", call.project))?;
    Ok(
        json!({ "rootFiles": root_files, "configErrors": config_errors, "program": program, "diagnostics": diagnostics, "files": files }),
    )
}

pub(crate) fn finished(result: Value, started: Instant) -> Answer {
    let count = result["diagnostics"].as_array().map_or(0, Vec::len);
    Answer {
        status: 0,
        stderr: format!(
            "type check: {count} diagnostics; {:.0} ms",
            started.elapsed().as_secs_f64() * 1e3
        ),
        report: None,
        findings: Some(result),
        id: None,
    }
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
    if result.is_err() {
        server.channel.mark_broken();
    }
    if server.close().is_ok() && server.channel.is_usable() {
        *kept = Some(Kept::new(&call.compiler, version, server));
    }
    match result {
        Ok(result) => finished(result, started),
        Err(error) => Answer::failed(serve::TYPES_UNAVAILABLE, format!("types unavailable: {error}")),
    }
}

#[cfg(test)]
#[path = "typecheck_tests.rs"]
mod tests;
