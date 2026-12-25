//! `rust`, `rust-structure` and `rust-reuse`: custom rules and token duplicates as the findings report, the
//! structure facts of each `fn`, and near-duplicate units per file.
use super::Rust;
use super::context::Listed;
use crate::cli::args::{self, Args};
use crate::engine::report::{self, Reason};
use crate::engine::{self, Language};
use rayon::prelude::*;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

/// Folders a walk leaves out: build output, dependencies and hidden folders.
const SKIPPED_FOLDERS: &[&str] = &["target", "node_modules"];

/// The `.rs` files under the roots, sorted; a root that is a file is taken as it is.
pub fn walk(roots: &[PathBuf]) -> Vec<PathBuf> {
    let skipped = |entry: &walkdir::DirEntry| {
        let name = entry.file_name().to_string_lossy();
        entry.depth() > 0
            && entry.file_type().is_dir()
            && (name.starts_with('.') || SKIPPED_FOLDERS.contains(&name.as_ref()))
    };
    let mut files: Vec<PathBuf> = roots
        .iter()
        .flat_map(|root| {
            walkdir::WalkDir::new(root)
                .into_iter()
                .filter_entry(|entry| !skipped(entry))
                .filter_map(Result::ok)
        })
        .filter(|entry| {
            entry.file_type().is_file() && entry.path().extension().is_some_and(|extension| extension == "rs")
        })
        .map(walkdir::DirEntry::into_path)
        .collect();
    files.sort();
    files
}

struct Given {
    files: Vec<(String, String)>,
    out: Option<String>,
    rest: Vec<(String, String)>,
}

/// The files of `--files <list>` (path, tab, reported path) or of the folders named, and the flags left over.
fn given(command: &'static str, rest: &[String], flags: &[&str]) -> Given {
    let mut arguments = Args::new(command, rest);
    let (mut list, mut out, mut roots, mut left) = (None, None, Vec::new(), Vec::new());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            flag if flags.contains(&flag) => left.push((flag.to_string(), arguments.value(flag))),
            _ => roots.push(PathBuf::from(arguments.positional(argument))),
        }
    }
    let files = if let Some(list) = list {
        args::lines(&list)
            .into_iter()
            .map(|line| match line.split_once('\t') {
                Some((path, shown)) => (path.to_string(), shown.to_string()),
                None => (line.clone(), line),
            })
            .collect()
    } else {
        if roots.is_empty() {
            args::fail(&format!("{command}: needs --files or a folder"));
        }
        if let Some(missing) = roots.iter().find(|root| !root.exists()) {
            args::fail(&format!("{} does not exist", missing.display()));
        }
        walk(&roots)
            .into_iter()
            .map(|path| (path.display().to_string(), path.display().to_string()))
            .collect()
    };
    Given { files, out, rest: left }
}

/// `rust <folder or file>... [--files <list>] [--custom-rules <path>]... [--rules <id>|custom/<id>,...] [--duplicates
/// <tokens>] [--depth] [--imports]
/// [--out <file>]`: the findings report with each function's metrics and the token duplicates. Without
/// `--rules` every built-in rule runs, and the custom rules of `--custom-rules`; with it, only the rules it names.
/// `--depth` adds one row per module with its interface, implementation and shallow verdict, and the design facts
/// (`design`); `--imports` one row per import from a listed file to a listed file, and the module path of each file.
pub fn run(rest: &[String]) {
    let started = Instant::now();
    let mut rest = rest.to_vec();
    let modelled = rest.iter().any(|argument| argument == "--depth");
    let graphed = rest.iter().any(|argument| argument == "--imports");
    rest.retain(|argument| argument != "--depth" && argument != "--imports");
    let given = given("rust", &rest, &["--custom-rules", "--rules", "--duplicates"]);
    let custom_paths: Vec<PathBuf> = given
        .rest
        .iter()
        .filter(|(flag, _)| flag == "--custom-rules")
        .map(|(_, value)| PathBuf::from(value))
        .collect();
    let named: Vec<String> = given
        .rest
        .iter()
        .filter(|(flag, _)| flag == "--rules")
        .flat_map(|(_, value)| {
            value
                .split(',')
                .filter(|name| !name.is_empty())
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .collect();
    let built_in = super::rules::ids();
    if let Some(unknown) = named
        .iter()
        .find(|name| !name.starts_with("custom/") && !built_in.contains(&name.as_str()))
    {
        args::fail(&format!("unknown rules: {unknown} (built-in: {})", built_in.join(", ")));
    }
    let custom_named: Vec<String> = named
        .iter()
        .filter(|name| name.starts_with("custom/"))
        .cloned()
        .collect();
    let min_tokens = given
        .rest
        .iter()
        .rev()
        .find(|(flag, _)| flag == "--duplicates")
        .map_or(0, |(_, value)| {
            value
                .parse()
                .unwrap_or_else(|_| args::fail(&format!("rust: --duplicates needs a number, not {value:?}")))
        });
    if named.is_empty() && !custom_paths.is_empty() || !custom_named.is_empty() {
        let only = (!named.is_empty()).then_some(custom_named.as_slice());
        crate::custom::rust::activate(crate::cli::java::custom_rules(&custom_paths, only, |language| {
            language == crate::custom::language::Language::Rust
        }));
    }
    let paths: Vec<PathBuf> = given.files.iter().map(|(path, _)| PathBuf::from(path)).collect();
    let only = (!named.is_empty()).then_some(named.as_slice());
    let mut options = engine::Options::default();
    let files = listed(&given.files);
    let tests = std::sync::Arc::new(super::test_modules::TestModules::of(&files));
    options.language_mut::<super::Settings>().tests = tests.clone();
    let result = engine::runner::run_read(&paths, &Rust, only, min_tokens, &options, |at| files[at].file());
    let shown = |path: &str| {
        given
            .files
            .iter()
            .find(|(read, _)| read == path)
            .map_or(path.to_string(), |(_, shown)| shown.clone())
    };
    let format = report::Format::given();
    let mut hand_backs = report::HandBacks::default();
    for file in &result.broken_files {
        hand_backs.add(&shown(file), [report::EVERY_RULE.to_string()], Reason::Unparsed, None);
    }
    let findings: Vec<serde_json::Value> = result
        .findings
        .iter()
        .map(|found| {
            report::finding(
                &shown(&found.file),
                &found.rule,
                (found.line, found.column),
                None,
                &found.message,
                serde_json::Map::new(),
            )
        })
        .collect();
    let value = if format == report::Format::Sarif {
        report::sarif(&findings, hand_backs.list())
    } else {
        let functions: Vec<_> = result
            .functions
            .iter()
            .map(|function| engine::FunctionMetric {
                file: shown(&function.file),
                ..function.clone()
            })
            .collect();
        let duplicates: Vec<serde_json::Value> = result.duplicates.iter().map(|duplicate| serde_json::json!({ "tokens": duplicate.tokens, "first": [shown(&duplicate.first.0), duplicate.first.1], "second": [shown(&duplicate.second.0), duplicate.second.1] })).collect();
        let mut extra = serde_json::Map::new();
        extra.insert("language".into(), "rust".into());
        extra.insert("files".into(), result.files.into());
        extra.insert("lines".into(), result.lines.into());
        extra.insert("functions".into(), serde_json::to_value(functions).expect("json"));
        extra.insert("duplicates".into(), duplicates.into());
        if modelled {
            extra.insert(
                "depth".into(),
                serde_json::to_value(depth(&files, &tests)).expect("json"),
            );
            let (design, repeats) = super::design::facts(&files, &tests);
            extra.insert("design".into(), serde_json::to_value(design).expect("json"));
            extra.insert("repeats".into(), repeats.into());
        }
        if graphed {
            let (rows, modules) = imports(&files, &tests);
            extra.insert("imports".into(), rows.into());
            extra.insert("modules".into(), modules.into());
        }
        report::report("rust", findings, hand_backs.list(), extra)
    };
    args::emit(given.out.as_deref(), &serde_json::to_string(&value).expect("json"));
    eprintln!(
        "{} files, {} lines, {} findings, {} functions, {} duplicates; {:.0} ms",
        result.files,
        result.lines,
        result.findings.len(),
        result.functions.len(),
        result.duplicates.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
}

fn listed(files: &[(String, String)]) -> Vec<Listed> {
    files
        .iter()
        .map(|(path, shown)| Listed::new(PathBuf::from(path), shown.clone()))
        .collect()
}

fn depth(listed: &[Listed], tests: &super::test_modules::TestModules) -> Vec<crate::context::depth::Depth> {
    let model = super::context::model(listed, tests);
    crate::context::depth::depths(&model.units, &model.incomplete)
}

/// The module graph of the listed files: which file each `use` and path outside test code reaches, with the module
/// paths of both ends when they are in one crate, and where each file sits in its crate.
fn imports(
    files: &[Listed],
    tests: &super::test_modules::TestModules,
) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    let shown: std::collections::HashMap<PathBuf, String> = files
        .iter()
        .map(|listed| (super::crates::normal(&listed.path), listed.shown.clone()))
        .collect();
    let found = each(files, "rust", |file, from| {
        let path = std::path::Path::new(&file.path);
        if tests.holds(path) {
            return (Vec::new(), None);
        }
        let model = super::crates::Model::of(file);
        let place = model.place();
        let row = |used: super::crates::Import| {
            let to = shown.get(&used.to)?;
            let mut row = serde_json::json!({ "from": from, "to": to, "names": [{ "name": used.name }], "reexport": used.reexport });
            if let Some(((_, own), module)) = place.as_ref().zip(used.module) {
                row["fromModule"] = own.clone().into();
                row["toModule"] = module.into();
            }
            Some(row)
        };
        let rows = model.imports().into_iter().filter_map(row).collect::<Vec<_>>();
        let placed = place
            .as_ref()
            .map(|(root, module)| serde_json::json!({ "file": from, "crate": root, "module": module }));
        (rows, placed)
    });
    let (rows, placed): (Vec<_>, Vec<_>) = found.into_iter().filter_map(Result::ok).unzip();
    (
        rows.into_iter().flatten().collect(),
        placed.into_iter().flatten().collect(),
    )
}

/// Each file parsed and checked against the guard, or why it is left out. A file given by value is dropped when its
/// work is done.
fn each<T: Send, F: std::borrow::Borrow<Listed>>(
    files: impl rayon::iter::IntoParallelIterator<Item = F, Iter: rayon::iter::IndexedParallelIterator>,
    command: &'static str,
    work: impl Fn(&engine::source::SourceFile, &str) -> T + Sync,
) -> Vec<Result<T, (String, String)>> {
    use rayon::prelude::*;
    files
        .into_par_iter()
        .map(|listed| {
            let listed = listed.borrow();
            let shown = &listed.shown;
            let parsed = || -> Result<T, String> {
                let file = listed.file().ok_or("cannot read or parse")?;
                if !engine::guard::within_limit(&file.tree) {
                    return Err(engine::guard::TOO_DEEP.to_string());
                }
                if Rust.broken(file) {
                    return Err("syntax error".to_string());
                }
                Ok(work(file, shown))
            };
            engine::guard::file(command, shown, parsed)
                .and_then(|done| done)
                .map_err(|reason| (shown.clone(), reason))
        })
        .collect()
}

/// `rust-structure <folder>... | --files <list> [--out <file>]`: `{summary, functions, unparsed}`, one entry per
/// function as `structure::Function` describes it.
pub fn structure(rest: &[String]) {
    let started = Instant::now();
    let mut rest = rest.to_vec();
    let only_tests = rest.iter().any(|argument| argument == "--test-files");
    rest.retain(|argument| argument != "--test-files");
    let given = given("rust-structure", &rest, &[]);
    let files = listed(&given.files);
    if only_tests {
        let tests = super::test_modules::TestModules::alone(files);
        let declared: Vec<&String> = given
            .files
            .iter()
            .filter(|(path, _)| tests.holds(std::path::Path::new(path)))
            .map(|(_, shown)| shown)
            .collect();
        args::emit(
            given.out.as_deref(),
            &serde_json::json!({ "testFiles": declared }).to_string(),
        );
        return;
    }
    let tests = super::test_modules::TestModules::of(&files);
    let counted = each(files, "rust-structure", |file, shown| {
        let functions: Vec<_> = super::structure::functions_in(file, tests.holds(std::path::Path::new(&file.path)))
            .into_iter()
            .map(|function| super::structure::Function {
                source: shown.to_string(),
                ..function
            })
            .collect();
        (file.text.lines().count(), functions)
    });
    let (mut lines, mut functions, mut unparsed) = (0, Vec::new(), Vec::new());
    for result in counted {
        match result {
            Ok((count, found)) => {
                lines += count;
                functions.extend(found);
            }
            Err((file, reason)) => unparsed.push(serde_json::json!({ "file": file, "reason": reason })),
        }
    }
    let summary = serde_json::json!({ "files": given.files.len(), "lines": lines, "functions": functions.len() });
    let value = serde_json::json!({ "summary": summary, "functions": functions, "unparsed": unparsed });
    args::emit(given.out.as_deref(), &serde_json::to_string(&value).expect("json"));
    eprintln!(
        "{} files, {lines} lines, {} functions, {} unparsed; {:.0} ms",
        given.files.len(),
        functions.len(),
        unparsed.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
}

#[derive(serde::Serialize)]
struct ReuseLine<'r> {
    path: &'r str,
    #[serde(rename = "nearDuplicateUnits")]
    units: &'r [crate::near::units::Unit],
}

/// `rust-reuse <folder>... | --files <list> [--out <file>]`: one JSON line per file, `{path, nearDuplicateUnits}`,
/// or `{path, unparsed}`.
pub fn reuse(rest: &[String]) {
    let given = given("rust-reuse", rest, &[]);
    let held = listed(&given.files);
    let mut files = each(&held, "rust-reuse", |file, shown| {
        (shown.to_string(), super::standing::read(file, shown))
    });
    super::standing::settle(&mut files.iter_mut().flatten().map(|(_, read)| read).collect::<Vec<_>>());
    drop(held);
    let line = |file: Result<(String, super::standing::Read), (String, String)>| match file {
        Ok((path, read)) => serde_json::to_string(&ReuseLine {
            path: &path,
            units: &read.units,
        })
        .expect("units are JSON"),
        Err((path, reason)) => serde_json::json!({ "path": path, "unparsed": reason }).to_string(),
    };
    let lines: Vec<String> = files.into_par_iter().map(line).collect();
    let mut sink = args::sink(given.out.as_deref());
    for line in lines {
        writeln!(sink, "{line}").unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
    }
    sink.flush()
        .unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
}
