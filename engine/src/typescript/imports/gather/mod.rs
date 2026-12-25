//! The files dependency-cruiser starts a cruise from, gathered the way its `gather-initial-sources` walks the
//! directories it is given: every entry whose path matches neither the `exclude` nor the `doNotFollow` pattern, as
//! `RegExp.prototype.test` matches it, is followed when `stat` calls it a directory and kept when it has a scannable
//! extension and matches `includeOnly`. Anything the walk cannot answer the same way makes it give up, and the caller
//! gathers the files itself.
#[cfg(test)]
mod tests;
mod walk;

use crate::typescript::js_regex::JsRegex;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    roots: Vec<Root>,
    skip: Vec<String>,
    include_only: Option<String>,
    extensions: Vec<String>,
}

#[derive(Deserialize)]
struct Root {
    path: String,
    prefix: String,
}

/// `typescript-gather-sources --request <file> --out <file>`: the request holds `roots` (each a directory to walk,
/// `path` on disk and `prefix`, the text its entries' paths start with), `skip` (the patterns of entries not to walk
/// into or keep), `includeOnly` (the pattern kept files match, or null) and `extensions` (the scannable ones). The out
/// file gets `{"files": [...]}` in walk order, or `{"fallback": reason}`.
pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("typescript-gather-sources", args);
    let (mut request, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--request" => request = Some(arguments.value("--request")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let (request, out) = (
        arguments.required(request, "--request"),
        arguments.required(out, "--out"),
    );
    let request: Request = serde_json::from_str(&crate::cli::args::read(&request)).unwrap_or_else(|problem| {
        crate::cli::fail(&format!(
            "typescript-gather-sources: {request} is not a request: {problem}"
        ))
    });
    let answer = match gathered(&request) {
        Ok(files) => json!({ "files": files }),
        Err(reason) => json!({ "fallback": reason }),
    };
    crate::cli::args::write(&out, &answer.to_string());
}

fn compiled(pattern: &str) -> Result<JsRegex, String> {
    JsRegex::new(pattern, "").ok_or_else(|| format!("pattern {pattern} is not one the engine matches"))
}

fn gathered(request: &Request) -> Result<Vec<String>, String> {
    let filters = walk::Filters {
        skip: request
            .skip
            .iter()
            .map(|pattern| compiled(pattern))
            .collect::<Result<_, _>>()?,
        include_only: request.include_only.as_deref().map(compiled).transpose()?,
        extensions: request.extensions.iter().map(String::as_str).collect(),
    };
    let mut files = Vec::new();
    for root in &request.roots {
        walk::directory(std::path::Path::new(&root.path), &root.prefix, &filters, &mut files)?;
    }
    Ok(files)
}
