mod classes;
mod imports;
mod metrics;
pub(crate) mod tree;
use crate::{
    cli::{Args, args, fail},
    custom::{self, language::Language, rust::Compiled},
    engine::{guard, report},
};
use rayon::prelude::*;
use ruff_python_ast::{Mod, PythonVersion, Stmt, visitor::Visitor};
use ruff_python_parser::{Mode, ParseOptions, parse};
use ruff_text_size::{Ranged, TextSize};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

struct Lines(Vec<usize>);
impl Lines {
    fn line(&self, at: TextSize) -> usize {
        self.0.partition_point(|start| *start <= at.to_usize())
    }

    fn definition(&self, s: &Stmt) -> usize {
        self.line(match s {
            Stmt::FunctionDef(f) => f.name.start(),
            Stmt::ClassDef(c) => c.name.start(),
            _ => s.start(),
        })
    }
}

struct Facts {
    findings: Vec<Value>,
    functions: Vec<Value>,
    classes: Value,
    imports: Vec<Value>,
}

fn parsed(text: &str) -> Result<ruff_python_parser::Parsed<Mod>, String> {
    if text.contains('\0') {
        return Err("source contains a NUL byte".into());
    }
    let options = ParseOptions::from(Mode::Module).with_target_version(PythonVersion::PY315);
    let parsed = parse(text, options).map_err(|error| error.to_string())?;
    tree::check_depth(parsed.syntax())?;
    Ok(parsed)
}

fn analyze(file: &str, text: &str, rules: &[Compiled]) -> Result<Facts, String> {
    let parsed = parsed(text)?;
    let findings = if rules.is_empty() {
        vec![]
    } else {
        let tree = tree::build(parsed.syntax(), text);
        custom::rust::python(&tree, text, file, rules)
            .into_iter()
            .map(|f| report::finding(file, &f.rule, (f.line, f.column), f.end, &f.message, Map::new()))
            .collect()
    };
    let Mod::Module(module) = parsed.syntax() else {
        unreachable!()
    };
    let lines = Lines(
        std::iter::once(0)
            .chain(text.match_indices('\n').map(|(at, _)| at + 1))
            .collect(),
    );
    let mut metrics = metrics::Metrics {
        file,
        lines: &lines,
        functions: vec![],
        classes: vec![],
        owners: vec![],
        method: false,
        statement: 0,
        assigned: None,
    };
    metrics.visit_body(&module.body);
    metrics
        .functions
        .sort_by_key(|item| (item["start"].as_u64(), std::cmp::Reverse(item["end"].as_u64())));
    let (imports, flat) = imports::scan(&module.body, file, &lines);
    Ok(Facts {
        findings,
        functions: metrics.functions,
        classes: json!({"classes":metrics.classes,"imports":flat}),
        imports,
    })
}

fn decoded(bytes: &[u8]) -> Result<String, String> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let encoding = match &declared(bytes) {
        None => encoding_rs::UTF_8,
        Some(name) => match encoding_rs::Encoding::for_label(label(name).as_bytes()) {
            Some(encoding) => encoding,
            None if bytes.is_ascii() => encoding_rs::UTF_8,
            None => return Err(format!("unknown encoding {name}")),
        },
    };
    encoding
        .decode_without_bom_handling_and_without_replacement(bytes)
        .map(std::borrow::Cow::into_owned)
        .ok_or_else(|| format!("not valid {}", encoding.name()))
}

fn declared(bytes: &[u8]) -> Option<String> {
    for line in bytes.split(|byte| *byte == b'\n').take(2) {
        let line = String::from_utf8_lossy(line);
        let line = line.trim_start_matches([' ', '\t', '\x0c']).trim_end();
        if !line.is_empty() && !line.starts_with('#') {
            return None;
        }
        if let Some(name) = line.strip_prefix('#').and_then(coding) {
            return Some(name);
        }
    }
    None
}

fn label(name: &str) -> String {
    let name = name.replace('_', "-");
    if name.starts_with("latin-1") || name.starts_with("iso-latin-1") {
        "latin1".into()
    } else if name.starts_with("utf-8-") || name == "u8" {
        "utf-8".into()
    } else {
        name
    }
}

fn coding(comment: &str) -> Option<String> {
    comment.match_indices("coding").find_map(|(at, word)| {
        let name = comment[at + word.len()..].strip_prefix([':', '='])?.trim_start();
        let end = name.find(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c));
        let name = &name[..end.unwrap_or(name.len())];
        (!name.is_empty()).then(|| name.to_ascii_lowercase())
    })
}

fn read(root: &Path, file: &str, rules: &[Compiled]) -> Result<Facts, String> {
    let bytes = std::fs::read(root.join(file)).map_err(|e| e.to_string())?;
    let text = decoded(&bytes)?.replace("\r\n", "\n").replace('\r', "\n");
    analyze(file, &text, rules)
}

pub fn run(arguments: &[String]) {
    let mut args = Args::new("python", arguments);
    let mut files = Vec::new();
    let mut input = false;
    let mut root = PathBuf::from(".");
    let mut out = None;
    let mut rules = Vec::<PathBuf>::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--files" => {
                input = true;
                files.extend(args::lines(&args.value(&arg)));
            }
            "--root" => root = args.value(&arg).into(),
            "--out" => out = Some(args.value(&arg)),
            "--custom-rules" => rules.push(args.value(&arg).into()),
            _ => {
                input = true;
                let path = args.positional(arg);
                let mut found = Vec::new();
                for item in walkdir::WalkDir::new(path) {
                    let entry = item.unwrap_or_else(|e| fail(&e.to_string()));
                    let path = entry.path();
                    if entry.file_type().is_file()
                        && matches!(path.extension().and_then(|s| s.to_str()), Some("py" | "pyi"))
                    {
                        found.push(path.to_string_lossy().into_owned());
                    }
                }
                found.sort();
                files.extend(found)
            }
        }
    }
    if !input {
        fail("python: provide files or a source folder");
    }
    let loaded = custom::load(&rules);
    if let Some(problem) = loaded.problems.first() {
        fail(&problem.to_string())
    }
    let compiled: Vec<_> = loaded
        .rules
        .iter()
        .filter(|(_, r)| r.language == Language::Python)
        .map(|(_, r)| custom::rust::compile(r))
        .collect();
    let results: Vec<_> = files
        .par_iter()
        .map(|file| guard::file("python", file, || read(&root, file, &compiled)).and_then(|v| v))
        .collect();
    let mut findings = Vec::new();
    let mut functions = Vec::new();
    let mut classes = Map::new();
    let mut imports = Map::new();
    for (file, result) in files.into_iter().zip(results) {
        match result {
            Ok(facts) => {
                findings.extend(facts.findings);
                functions.extend(facts.functions);
                classes.insert(file.clone(), facts.classes);
                imports.insert(file, Value::Array(facts.imports));
            }
            Err(problem) => findings.push(report::finding(
                &file,
                "rules-skipped",
                (1, 1),
                None,
                &format!("Cannot analyze Python source. {problem}"),
                Map::new(),
            )),
        }
    }
    let mut extra = Map::new();
    extra.insert("functions".into(), Value::Array(functions));
    extra.insert("classes".into(), Value::Object(classes));
    extra.insert("imports".into(), Value::Object(imports));
    let output = match report::Format::given() {
        report::Format::Sarif => report::sarif(&findings, &[]),
        _ => report::report("python", findings, &[], extra),
    };
    args::emit(out.as_deref(), &output.to_string());
}
