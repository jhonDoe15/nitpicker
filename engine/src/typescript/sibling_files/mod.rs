//! `typescript-sibling-files --request <file> [--out <file>]`: the files of a workspace's other packages that the
//! structure analyzer adds to a package's program, as `relevantSiblingFiles` picks them from `codeFilesUnder` of the
//! sibling packages. The request is JSON: `projectRoot`, `roots` (the sibling packages, in order), `packages`
//! (`dir` and `name` of every workspace package, in order), `excludedGlobs`, `aliases` (`paths` patterns with their
//! absolute targets, in order), `baseUrl` (absolute, or null) and `scans` (the run's import scans folder, or null).
//! The answer is `{files}`, or `{handBack}` with the reason when only Node can decide; Node then picks them itself.
mod reach;
mod scans;
pub(crate) mod text;
mod walk;

use reach::{Package, Resolution};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Instant;

fn texts(value: Option<&Value>) -> Option<Vec<String>> {
    value?
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(String::from))
        .collect()
}

struct Request {
    project_root: String,
    roots: Vec<String>,
    packages: Vec<Package>,
    excluded_globs: Vec<String>,
    aliases: Vec<(String, Vec<String>)>,
    base_url: Option<String>,
    scans: Option<String>,
}

fn package_of(value: &Value) -> Option<Package> {
    Some(Package {
        dir: value.get("dir")?.as_str()?.to_string(),
        name: value.get("name")?.as_str()?.to_string(),
    })
}

fn alias_of(value: &Value) -> Option<(String, Vec<String>)> {
    let [pattern, targets] = value.as_array()?.as_slice() else {
        return None;
    };
    Some((pattern.as_str()?.to_string(), texts(Some(targets))?))
}

fn optional_text(value: Option<&Value>) -> Option<Option<String>> {
    match value {
        None | Some(Value::Null) => Some(None),
        Some(Value::String(text)) => Some(Some(text.clone())),
        Some(_) => None,
    }
}

fn request_of(value: &Value) -> Option<Request> {
    Some(Request {
        project_root: value.get("projectRoot")?.as_str()?.to_string(),
        roots: texts(value.get("roots"))?,
        packages: value
            .get("packages")?
            .as_array()?
            .iter()
            .map(package_of)
            .collect::<Option<_>>()?,
        excluded_globs: texts(value.get("excludedGlobs"))?,
        aliases: value
            .get("aliases")?
            .as_array()?
            .iter()
            .map(alias_of)
            .collect::<Option<_>>()?,
        base_url: optional_text(value.get("baseUrl"))?,
        scans: optional_text(value.get("scans"))?,
    })
}

fn is_absolute_path(path: &str) -> bool {
    path.starts_with('/')
        && !path
            .split('/')
            .skip(1)
            .any(|part| part.is_empty() || part == "." || part == "..")
}

fn unsure(request: &Request) -> Option<String> {
    if let Some(glob) = request
        .excluded_globs
        .iter()
        .find(|glob| !text::glob_is_supported(glob))
    {
        return Some(format!("the excluded glob {glob} is not one the engine matches"));
    }
    let mut paths = std::iter::once(&request.project_root)
        .chain(&request.roots)
        .chain(request.packages.iter().map(|it| &it.dir));
    paths
        .find(|path| !is_absolute_path(path))
        .map(|path| format!("{path} is not a plain absolute path"))
}

fn answer(request: &Request) -> Result<Vec<String>, String> {
    if let Some(reason) = unsure(request) {
        return Err(reason);
    }
    let walk = walk::Walk {
        project_root: &request.project_root,
        excluded_globs: &request.excluded_globs,
    };
    let files = walk.code_files(&request.roots)?;
    let scans = scans::scans_of(&files, request.scans.as_deref().map(Path::new))?;
    let resolution = Resolution {
        project_root: &request.project_root,
        packages: &request.packages,
        aliases: &request.aliases,
        base_url: request.base_url.as_deref(),
    };
    Ok(reach::relevant_files(&resolution, &files, &scans))
}

pub fn run(args: &[String]) {
    let started = Instant::now();
    let mut arguments = crate::cli::args::Args::new("typescript-sibling-files", args);
    let (mut request, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--request" => request = Some(arguments.value("--request")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let path = arguments.required(request, "--request");
    let value: Value = serde_json::from_str(&crate::cli::args::read(&path))
        .unwrap_or_else(|problem| crate::cli::args::fail(&format!("{path} is not JSON: {problem}")));
    let request =
        request_of(&value).unwrap_or_else(|| crate::cli::args::fail(&format!("{path} is not a sibling files request")));
    let line = match answer(&request) {
        Ok(files) => json!({ "files": files }),
        Err(reason) => json!({ "handBack": reason }),
    };
    crate::cli::args::emit(out.as_deref(), &line.to_string());
    eprintln!(
        "{} roots; {:.0} ms",
        request.roots.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
}

#[cfg(test)]
mod tests;
