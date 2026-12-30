//! The modules each file names, as dependency-cruiser extracts them before it resolves them: what the TypeScript
//! parser finds, and which of those survive the transpile to JavaScript, which marks the rest pre-compilation only.
mod directives;
mod extract;
mod factories;
pub mod gather;
mod kept;
pub mod resolve;
mod transpile;

pub use transpile::Transpile;

use crate::typescript::resolve::side::is_typescript;
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

/// The modules a parsed file names, each with the kind of its statement.
pub(crate) fn listed(parsed: &crate::typescript::ParsedFile) -> Result<Vec<(String, &'static str)>, String> {
    extract::dependencies(parsed)
}

/// What a file names: each dependency with the kind of its statement, and the names, each with whether an `import()`
/// has it, that are left in the JavaScript the file compiles to.
pub struct FileImports {
    pub dependencies: Vec<(String, &'static str)>,
    pub kept: Vec<(String, bool)>,
}

/// `typescript-import-extract --files <list> [--out <file>]`: the header line, then one JSON line per listed file,
/// with `dependencies` in the order the TypeScript extraction of dependency-cruiser lists them and `kept` the
/// `[module, dynamic, moduleSystem]` that the extraction from the transpiled JavaScript finds, or with `handBack` and
/// the reason the caller has to extract the file itself. With `--extensions <comma list>` each line also carries
/// `resolved`, the absolute file for every relative module name the engine resolves like enhanced-resolve, and
/// `missing`, the names enhanced-resolve finds nothing for; the rest is left out.
/// `--paths <file>` adds bare names: the file holds the tsconfig path mapping entries (an empty list when there is no
/// tsconfig path plugin), and names are looked up there first, then in `node_modules`.
pub fn run(args: &[String]) {
    let started = Instant::now();
    let (options, args) = split_options(args);
    let (files, out) = crate::cli::typescript::listed_files("typescript-import-extract", &args);
    let resolver = options.extensions.map(|extensions| {
        let mapping = options
            .paths
            .map(|file| resolve::mappings(&crate::cli::args::read(&file)));
        resolve::Resolver::new(extensions, mapping)
    });
    let transpile = &options.transpile;
    let lines: Vec<String> = files
        .par_iter()
        .map(|(path, display)| line(path, display, transpile, resolver.as_ref()).to_string())
        .collect();
    let mut sink = crate::cli::args::sink(out.as_deref());
    crate::cli::typescript::write_header(&mut sink, "typescript-import-extract");
    for text in &lines {
        writeln!(sink, "{text}").expect("write");
    }
    drop(sink);
    eprintln!("{} files; {:.0} ms", files.len(), started.elapsed().as_secs_f64() * 1e3);
}

#[derive(Default)]
struct Options {
    extensions: Option<Vec<String>>,
    paths: Option<String>,
    transpile: transpile::Transpile,
}

/// Takes `--extensions` and `--paths` out of the arguments, because `listed_files` is shared and rejects flags it does
/// not know.
fn split_options(args: &[String]) -> (Options, Vec<String>) {
    let mut options = Options::default();
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--extensions" => {
                index += 1;
                let list = args
                    .get(index)
                    .unwrap_or_else(|| crate::cli::fail("typescript-import-extract: --extensions needs a value"));
                let extensions = list.split(',').filter(|part| !part.is_empty()).map(str::to_string);
                options.extensions = Some(extensions.collect());
            }
            "--paths" => {
                index += 1;
                options.paths = Some(
                    args.get(index)
                        .unwrap_or_else(|| crate::cli::fail("typescript-import-extract: --paths needs a value"))
                        .clone(),
                );
            }
            "--transpile" => {
                index += 1;
                let spec = args
                    .get(index)
                    .unwrap_or_else(|| crate::cli::fail("typescript-import-extract: --transpile needs a value"));
                options.transpile = transpile::Transpile::parse(spec).unwrap_or_else(|error| {
                    crate::cli::fail(&format!("typescript-import-extract: --transpile: {error}"))
                });
            }
            _ => rest.push(args[index].clone()),
        }
        index += 1;
    }
    (options, rest)
}

/// The module names of the file, from both extractions, resolved against the file's directory: `resolved` maps the
/// names enhanced-resolve finds to their files, `missing` lists the names it finds nothing for.
fn resolved(path: &str, imports: &FileImports, resolver: &resolve::Resolver) -> (Value, Value) {
    let named = imports.dependencies.iter().map(|(module, _)| module.as_str());
    let modules: BTreeSet<&str> = named
        .chain(imports.kept.iter().map(|(module, _)| module.as_str()))
        .collect();
    let dir = Path::new(path).parent().unwrap_or(Path::new("/"));
    let mut found = serde_json::Map::new();
    let mut missing = Vec::new();
    for module in modules {
        match resolver.answer(dir, module) {
            resolve::Answer::Found(file) => {
                found.insert(module.to_string(), Value::String(file));
            }
            resolve::Answer::Missing => missing.push(Value::String(module.to_string())),
            resolve::Answer::Unknown => {}
        }
    }
    (Value::Object(found), Value::Array(missing))
}

fn line(path: &str, display: &str, transpile: &transpile::Transpile, resolver: Option<&resolve::Resolver>) -> Value {
    let entry = crate::engine::guard::file("typescript-import-extract", display, || of_file(path, transpile));
    match entry.and_then(|entry| entry) {
        Ok(imports) => {
            let mut entry = json!({ "file": display, "dependencies": imports.dependencies, "kept": imports.kept });
            if let Some(resolver) = resolver {
                let (found, missing) = resolved(path, &imports, resolver);
                entry["resolved"] = found;
                entry["missing"] = missing;
            }
            entry
        }
        Err(reason) => {
            crate::engine::report::fact_hand_back_line(display, crate::engine::report::Reason::Unparsed, Some(&reason))
        }
    }
}

/// Whether the transpile step of dependency-cruiser rewrites the file: TypeScript sources go through the compiler,
/// JavaScript sources are read as they are.
fn is_transpiled(path: &str) -> bool {
    is_typescript(path)
}

/// What the file at `path` names, or why dependency-cruiser has to read it.
pub fn of_file(path: &str, transpile: &Transpile) -> Result<FileImports, String> {
    let text = crate::engine::encoding::read_typescript(path).map_err(|error| error.to_string())?;
    let (dependencies, kept) = super::with_parsed(path, &text, |parsed| {
        if parsed.panicked || !parsed.errors.is_empty() {
            return Err(parsed.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
        }
        let dependencies = extract::dependencies(parsed)?;
        let kept = match (is_transpiled(path), as_tsx(path, transpile)) {
            (false, _) => Some(kept::read_as_is(parsed)?),
            (true, false) => Some(kept::transpiled(parsed, transpile, path)?),
            (true, true) => None,
        };
        Ok((dependencies, kept))
    })?;
    match kept {
        Some(kept) => Ok(FileImports { dependencies, kept }),
        None => super::with_parsed_tsx(path, &text, |parsed| {
            if parsed.panicked || !parsed.errors.is_empty() {
                return Err(format!(
                    "read as TSX: {}",
                    parsed.errors.first().map_or("unparsed", String::as_str)
                ));
            }
            let kept = kept::transpiled(parsed, transpile, path)?;
            Ok(FileImports { dependencies, kept })
        }),
    }
}

/// Whether the transpile reads a TypeScript source as TSX while its own extension says TS: dependency-cruiser names
/// the compiler input `.tsx` whenever the tsconfig sets `jsx`.
fn as_tsx(path: &str, transpile: &transpile::Transpile) -> bool {
    transpile.tsx && !path.to_ascii_lowercase().ends_with(".tsx")
}
