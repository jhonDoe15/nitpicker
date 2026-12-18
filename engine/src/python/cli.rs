//! `python`, `python-structure`, `python-import-scan`, and `python-reuse` subcommands.
use super::{duplicate_tokens, facts, imports, parse_file, parse_target_version, structure, units};
use crate::cli::args::{self, Args};
use crate::engine::finding::Finding;
use crate::engine::report::{self, Reason};
use crate::engine::{FunctionMetric, guard, runner};
use rayon::prelude::*;
use ruff_python_ast::PythonVersion;
use serde::Deserialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

const SKIPPED_FOLDERS: &[&str] = &[
    "__pycache__",
    "venv",
    "env",
    ".venv",
    "node_modules",
    "site-packages",
    "build",
    "dist",
    "target",
];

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
            entry.file_type().is_file()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext == "py" || ext == "pyi")
        })
        .map(walkdir::DirEntry::into_path)
        .collect();
    files.sort();
    files
}

struct Given {
    files: Vec<(String, String)>,
    out: Option<String>,
    version: PythonVersion,
    rest: Vec<(String, String)>,
}

fn given(command: &'static str, rest: &[String], flags: &[&str]) -> Given {
    let mut arguments = Args::new(command, rest);
    let (mut list, mut out, mut version, mut roots, mut left) =
        (None, None, PythonVersion::latest(), Vec::new(), Vec::new());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            "--target-version" => {
                let raw = arguments.value("--target-version");
                version = parse_target_version(&raw).unwrap_or_else(|err| args::fail(&err));
            }
            flag if flags.contains(&flag) => left.push((flag.to_string(), arguments.value(flag))),
            _ => roots.push(PathBuf::from(arguments.positional(argument))),
        }
    }
    let files = match list {
        Some(list) => args::lines(&list)
            .into_iter()
            .map(|line| match line.split_once('\t') {
                Some((path, shown)) => (path.to_string(), shown.to_string()),
                None => (line.clone(), line),
            })
            .collect(),
        None => {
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
        }
    };
    Given { files, out, version, rest: left }
}

/// `python <folder or file>... [--files <list>] [--custom-rules <path>]... [--rules custom/<id>,...]
/// [--duplicates <tokens>] [--target-version <py3X>] [--out <file>] [--format json|sarif]`:
/// runs custom Python rules, function metrics and token duplicates on the shared pool with strict parse policy.
pub fn run(rest: &[String]) {
    let started = Instant::now();
    let given = given("python", rest, &["--custom-rules", "--rules", "--duplicates"]);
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
    if let Some(unknown) = named.iter().find(|name| !name.starts_with("custom/")) {
        args::fail(&format!("unknown rules: {unknown} (built-in: none yet; custom rules use custom/<id>)"));
    }
    let min_tokens = given
        .rest
        .iter()
        .rev()
        .find(|(flag, _)| flag == "--duplicates")
        .map_or(0, |(_, value)| {
            value
                .parse()
                .unwrap_or_else(|_| args::fail(&format!("python: --duplicates needs a number, not {value:?}")))
        });
    let format = report::Format::given();
    if format == report::Format::Legacy {
        args::fail("python: --format is json or sarif");
    }
    if named.is_empty() && !custom_paths.is_empty() || !named.is_empty() {
        let only = (!named.is_empty()).then_some(named.as_slice());
        crate::custom::python::activate(crate::cli::java::custom_rules(&custom_paths, only, |language| {
            language == crate::custom::language::Language::Python
        }));
    }

    enum FileOutcome {
        Ok {
            shown: String,
            lines: usize,
            findings: Vec<Finding>,
            functions: Vec<FunctionMetric>,
            tokens: Vec<crate::engine::source::Token>,
        },
        Unparsed {
            shown: String,
            detail: String,
        },
    }

    let version = given.version;
    let outcomes: Vec<FileOutcome> = given
        .files
        .par_iter()
        .map(|(path, shown)| {
            let checked = || -> FileOutcome {
                match parse_file(Path::new(path), version) {
                    Err(detail) => FileOutcome::Unparsed { shown: shown.clone(), detail },
                    Ok(mut parsed) => {
                        parsed.path = shown.clone();
                        let lines = parsed.lines.line_count(&parsed.text);
                        let mut findings = Vec::new();
                        crate::custom::python::run(&parsed, &mut findings);
                        let functions = structure::engine_metrics(&parsed, shown);
                        let tokens = if min_tokens > 0 { duplicate_tokens(&parsed) } else { Vec::new() };
                        FileOutcome::Ok { shown: shown.clone(), lines, findings, functions, tokens }
                    }
                }
            };
            guard::file("python", shown, checked)
                .unwrap_or_else(|detail| FileOutcome::Unparsed { shown: shown.clone(), detail })
        })
        .collect();

    let mut total_lines = 0usize;
    let mut all_findings = Vec::new();
    let mut all_functions = Vec::new();
    let mut token_files = Vec::new();
    let mut hand_backs = report::HandBacks::default();

    for outcome in outcomes {
        match outcome {
            FileOutcome::Ok { shown, lines, findings, functions, tokens } => {
                total_lines += lines;
                all_findings.extend(findings);
                all_functions.extend(functions);
                if min_tokens > 0 {
                    token_files.push((shown, tokens));
                }
            }
            FileOutcome::Unparsed { shown, detail } => {
                hand_backs.add(&shown, [report::EVERY_RULE.to_string()], Reason::Unparsed, Some(detail));
            }
        }
    }
    all_findings.sort();
    let duplicates = if min_tokens > 0 { runner::duplicates(&token_files, min_tokens) } else { Vec::new() };

    let findings_json: Vec<serde_json::Value> = all_findings
        .iter()
        .map(|found| {
            report::finding(&found.file, &found.rule, (found.line, found.column), found.end, &found.message, serde_json::Map::new())
        })
        .collect();

    let value = if format == report::Format::Sarif {
        report::sarif(&findings_json, hand_backs.list())
    } else {
        let dup_json: Vec<serde_json::Value> = duplicates
            .iter()
            .map(|d| serde_json::json!({ "tokens": d.tokens, "first": [d.first.0, d.first.1], "second": [d.second.0, d.second.1] }))
            .collect();
        let mut extra = serde_json::Map::new();
        extra.insert("language".into(), "python".into());
        extra.insert("files".into(), given.files.len().into());
        extra.insert("lines".into(), total_lines.into());
        extra.insert("functions".into(), serde_json::to_value(&all_functions).expect("json"));
        extra.insert("duplicates".into(), dup_json.into());
        report::report("python", findings_json, hand_backs.list(), extra)
    };
    args::emit(given.out.as_deref(), &serde_json::to_string(&value).expect("json"));
    eprintln!(
        "{} files, {} lines, {} findings, {} functions, {} duplicates; {:.0} ms",
        given.files.len(),
        total_lines,
        all_findings.len(),
        all_functions.len(),
        duplicates.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
}

/// `python-structure --project <folder> --files <list> --structure <out.json> [--classes <out.json>] [--target-version <py3X>]`:
/// replaces `structure_metrics.py` and `class_metrics.py` with identical JSON output.
pub fn structure(rest: &[String]) {
    let mut arguments = Args::new("python-structure", rest);
    let (mut project, mut list, mut structure_out, mut classes_out, mut version) =
        (None, None, None, None, PythonVersion::latest());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--project" => project = Some(PathBuf::from(arguments.value("--project"))),
            "--files" => list = Some(arguments.value("--files")),
            "--structure" => structure_out = Some(arguments.value("--structure")),
            "--classes" => classes_out = Some(arguments.value("--classes")),
            "--target-version" => {
                let raw = arguments.value("--target-version");
                version = parse_target_version(&raw).unwrap_or_else(|err| args::fail(&err));
            }
            other => args::fail(&format!("python-structure: unexpected argument {other:?}")),
        }
    }
    let project = project.unwrap_or_else(|| args::fail("python-structure: needs --project <folder>"));
    let list = list.unwrap_or_else(|| args::fail("python-structure: needs --files <list>"));
    let structure_out = structure_out.unwrap_or_else(|| args::fail("python-structure: needs --structure <out>"));

    let files: Vec<(PathBuf, String)> = args::lines(&list)
        .into_iter()
        .map(|relative| (project.join(&relative), relative))
        .collect();
    let (functions, classes) = structure::analyze_files(&files, version).unwrap_or_else(|err| args::fail(&err));
    args::emit(Some(&structure_out), &serde_json::to_string(&functions).expect("json"));
    if let Some(classes_out) = classes_out {
        args::emit(Some(&classes_out), &serde_json::to_string(&classes).expect("json"));
    }
}

#[derive(Deserialize)]
struct ImportScanRequest {
    root: String,
    files: Vec<String>,
    #[serde(default)]
    facts: bool,
}

/// `python-import-scan --request <request.json> [--out <out.json>] [--target-version <py3X>]`:
/// replaces `import-scan.py` (both plain imports and `facts: true` mode) with identical JSON output.
pub fn import_scan(rest: &[String]) {
    let mut arguments = Args::new("python-import-scan", rest);
    let (mut request_path, mut out, mut version) = (None, None, PythonVersion::latest());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--request" => request_path = Some(arguments.value("--request")),
            "--out" => out = Some(arguments.value("--out")),
            "--target-version" => {
                let raw = arguments.value("--target-version");
                version = parse_target_version(&raw).unwrap_or_else(|err| args::fail(&err));
            }
            other => args::fail(&format!("python-import-scan: unexpected argument {other:?}")),
        }
    }
    let request_path = request_path.unwrap_or_else(|| args::fail("python-import-scan: needs --request <file>"));
    let raw = std::fs::read_to_string(&request_path)
        .unwrap_or_else(|err| args::fail(&format!("cannot read {request_path}: {err}")));
    let request: ImportScanRequest = serde_json::from_str(&raw)
        .unwrap_or_else(|err| args::fail(&format!("invalid request {request_path}: {err}")));
    let root = PathBuf::from(&request.root);

    let per_file: Vec<Option<(String, serde_json::Value)>> = request
        .files
        .par_iter()
        .map(|relative| {
            let work = || -> Option<(String, serde_json::Value)> {
                let full = root.join(relative);
                let parsed = parse_file(&full, version).ok()?;
                let value = if request.facts {
                    serde_json::to_value(facts::facts_of(&parsed, relative)).expect("json")
                } else {
                    serde_json::to_value(imports::imports_of(&parsed, relative)).expect("json")
                };
                Some((relative.clone(), value))
            };
            guard::file("python-import-scan", relative, work).ok().flatten()
        })
        .collect();

    let mut map = serde_json::Map::new();
    for entry in per_file.into_iter().flatten() {
        map.insert(entry.0, entry.1);
    }
    args::emit(out.as_deref(), &serde_json::to_string(&serde_json::Value::Object(map)).expect("json"));
}

/// `python-reuse <folder>... | --files <list> [--out <file>] [--target-version <py3X>]`:
/// header line, then one JSON line per file: `{path, nearDuplicateUnits}` or `{"handBack": ...}`.
pub fn reuse(rest: &[String]) {
    let given = given("python-reuse", rest, &[]);
    let version = given.version;
    let lines: Vec<serde_json::Value> = given
        .files
        .par_iter()
        .map(|(path, shown)| {
            let work = || match parse_file(Path::new(path), version) {
                Ok(parsed) => {
                    let bindings = facts::import_bindings(parsed.parsed.syntax());
                    let found = units::near_duplicate_units(&parsed, &bindings, shown);
                    serde_json::json!({ "path": shown, "nearDuplicateUnits": found })
                }
                Err(reason) => report::fact_hand_back_line(shown, Reason::Unparsed, Some(&reason)),
            };
            guard::file("python-reuse", shown, work)
                .unwrap_or_else(|reason| report::fact_hand_back_line(shown, Reason::Unparsed, Some(&reason)))
        })
        .collect();
    let mut sink = args::sink(given.out.as_deref());
    writeln!(sink, "{}", report::header("python-reuse")).unwrap_or_else(|err| args::fail(&format!("cannot write: {err}")));
    for line in lines {
        writeln!(sink, "{line}").unwrap_or_else(|err| args::fail(&format!("cannot write: {err}")));
    }
    sink.flush().unwrap_or_else(|err| args::fail(&format!("cannot write: {err}")));
}
