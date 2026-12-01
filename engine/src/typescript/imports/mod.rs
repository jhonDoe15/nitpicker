//! The modules each file names, as dependency-cruiser extracts them before it resolves them: what the TypeScript
//! parser finds, and which of those survive the transpile to JavaScript, which marks the rest pre-compilation only.
mod directives;
mod extract;
mod factories;
mod kept;
mod relative;

use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

/// `typescript-import-extract --files <list> [--out <file>]`: one JSON line per listed file, with `dependencies`
/// in the order the TypeScript extraction of dependency-cruiser lists them and `kept` the `[module, dynamic,
/// moduleSystem]` that the extraction from the transpiled JavaScript finds, or with `unread` and the reason the
/// caller has to extract the file itself. With `--extensions <comma list>` each line also carries `resolved`, the
/// absolute file for every relative module name the engine resolves like enhanced-resolve; the rest is left out.
pub fn run(args: &[String]) {
    let started = Instant::now();
    let (extensions, args) = split_extensions(args);
    let (files, out) = crate::listed_files(&args);
    let lines: Vec<String> = files.par_iter().map(|(path, display)| line(path, display, extensions.as_deref()).to_string()).collect();
    let mut sink: Box<dyn Write> = match out {
        Some(path) => Box::new(std::io::BufWriter::new(std::fs::File::create(path).expect("create"))),
        None => Box::new(std::io::BufWriter::new(std::io::stdout().lock())),
    };
    for text in &lines {
        writeln!(sink, "{text}").expect("write");
    }
    drop(sink);
    eprintln!("{} files; {:.0} ms", files.len(), started.elapsed().as_secs_f64() * 1e3);
}

/// Takes `--extensions` out of the arguments, because `listed_files` is shared and rejects flags it does not know.
fn split_extensions(args: &[String]) -> (Option<Vec<String>>, Vec<String>) {
    let mut extensions = None;
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--extensions" {
            index += 1;
            let list = args.get(index).expect("--extensions value");
            extensions = Some(list.split(',').filter(|part| !part.is_empty()).map(str::to_string).collect());
        } else {
            rest.push(args[index].clone());
        }
        index += 1;
    }
    (extensions, rest)
}

/// The relative module names of the file, from both extractions, resolved against the file's directory.
fn resolved(path: &str, dependencies: &[Value], kept: &[Value], extensions: &[String]) -> Value {
    let modules: BTreeSet<&str> = dependencies.iter().chain(kept).filter_map(|entry| entry.get(0)?.as_str()).collect();
    let dir = Path::new(path).parent().unwrap_or(Path::new("/"));
    let found: serde_json::Map<String, Value> = modules
        .into_iter()
        .filter_map(|module| Some((module.to_string(), Value::String(relative::resolve(dir, module, extensions)?))))
        .collect();
    Value::Object(found)
}

fn line(path: &str, display: &str, extensions: Option<&[String]>) -> Value {
    match file_entry(path) {
        Ok((dependencies, kept)) => {
            let mut entry = json!({ "file": display, "dependencies": dependencies, "kept": kept });
            if let Some(extensions) = extensions {
                entry["resolved"] = resolved(path, &dependencies, &kept, extensions);
            }
            entry
        }
        Err(reason) => json!({ "file": display, "unread": reason }),
    }
}

/// Whether the transpile step of dependency-cruiser rewrites the file: TypeScript sources go through the compiler,
/// JavaScript sources are read as they are.
fn is_transpiled(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".ts", ".tsx", ".mts", ".cts"].iter().any(|ending| lower.ends_with(ending))
}

fn file_entry(path: &str) -> Result<(Vec<Value>, Vec<Value>), String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    super::with_parsed(path, &text, |parsed| {
        if parsed.panicked || !parsed.errors.is_empty() {
            return Err(parsed.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
        }
        let dependencies = extract::dependencies(parsed)?;
        let kept = if is_transpiled(path) { kept::transpiled(parsed)? } else { kept::read_as_is(parsed)? };
        Ok((dependencies, kept))
    })
}
