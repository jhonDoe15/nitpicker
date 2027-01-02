//! `java-reuse-ahead <folder>`: the Java reuse step, or the source rules, started while the build runs. It reads
//! `request.json` of the folder, picks the sources, and writes what `java-reuse-rules` or `java-review` answers about
//! them. The process that runs waits for it, and ends the run when its standard input closes, which happens when the
//! process that started it is gone.
//!
//! `java-reuse-ahead <folder> --check <request> --out <file>` writes whether that run answers for the request: the
//! same files with the same text, the same modules and the same settings.
mod request;
mod supervisor;
#[cfg(test)]
mod tests;

use crate::cli::args;
use request::Request;
use std::path::Path;

pub const COMMAND: &str = "java-reuse-ahead";
const COMPUTE: &str = "--compute";
/// What the run read: written before the rules run, so a claim can tell early whether it is outdated.
const STAMPS: &str = "stamps.json";

/// Writes the answer about the request of `folder` into it.
fn compute(folder: &Path) -> Result<(), String> {
    let request = request::awaited(folder)?;
    let selection = request.selection()?;
    request::write_whole(&folder.join(STAMPS), &selection)?;
    let input = folder.join("in.jsonl");
    let lines = match &request.review {
        Some(rules) => request.review_lines(rules, &selection),
        None => request.lines(&selection),
    };
    std::fs::write(&input, lines).map_err(|problem| format!("cannot write the input: {problem}"))?;
    let text = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let out = folder.join("reuse.jsonl");
    if request.review.is_some() || !selection.files.is_empty() {
        let arguments = [
            "--in".to_string(),
            text("in.jsonl"),
            "--out".to_string(),
            text("reuse.jsonl"),
        ];
        match request.review {
            Some(_) => crate::java::review::run(&arguments),
            None => super::whole::run(&arguments),
        }
    } else {
        std::fs::write(&out, "").map_err(|problem| format!("cannot write the answer: {problem}"))?;
    }
    Ok(())
}

fn checked(folder: &Path, request: &str, out: &str) -> Result<(), String> {
    let request: Request = args::json(COMMAND, &args::read(request));
    let stored = std::fs::read_to_string(folder.join(STAMPS))
        .map_err(|problem| format!("cannot read the selection: {problem}"))?;
    let now = serde_json::to_string(&request.selection()?).map_err(|problem| problem.to_string())?;
    request::write_whole(Path::new(out), &(now == stored))
}

pub fn run(rest: &[String]) {
    let done = match rest {
        [folder] => {
            supervisor::watch(Path::new(folder));
            Ok(())
        }
        [folder, mode] if mode == COMPUTE => compute(Path::new(folder)),
        [folder, check, request, out, file] if check == "--check" && out == "--out" => {
            checked(Path::new(folder), request, file)
        }
        _ => Err(format!("usage: {COMMAND} <folder> [--check <request> --out <file>]")),
    };
    done.unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: {problem}")));
}
