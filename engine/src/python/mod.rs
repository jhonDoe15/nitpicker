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

struct Source<'a> {
    file: &'a str,
    text: &'a str,
}

fn custom_findings(parsed: &ruff_python_parser::Parsed<Mod>, source: &Source, rules: &[Compiled]) -> Vec<Value> {
    if rules.is_empty() {
        return vec![];
    }
    let tree = tree::build(parsed.syntax(), source.text);
    let subject = custom::rust::Subject {
        tree: &tree,
        text: source.text,
        path: source.file,
    };
    custom::rust::python(&subject, rules)
        .into_iter()
        .map(|f| report::finding(source.file, &f.rule, (f.line, f.column), f.end, &f.message, Map::new()))
        .collect()
}

fn analyze(file: &str, text: &str, rules: &[Compiled]) -> Result<Facts, String> {
    let parsed = parsed(text)?;
    let findings = custom_findings(&parsed, &Source { file, text }, rules);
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

#[derive(Default)]
struct Request {
    files: Vec<String>,
    input: bool,
    root: Option<PathBuf>,
    out: Option<String>,
    rules: Vec<PathBuf>,
}

fn sources(path: &str) -> Vec<String> {
    let mut found: Vec<String> = walkdir::WalkDir::new(path)
        .into_iter()
        .map(|item| item.unwrap_or_else(|e| fail(&e.to_string())))
        .filter(|entry| entry.file_type().is_file())
        .map(walkdir::DirEntry::into_path)
        .filter(|path| matches!(path.extension().and_then(|s| s.to_str()), Some("py" | "pyi")))
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

impl Request {
    fn of(arguments: &[String]) -> Self {
        let mut args = Args::new("python", arguments);
        let mut request = Self::default();
        while let Some(arg) = args.next() {
            request.read(arg, &mut args);
        }
        if !request.input {
            fail("python: provide files or a source folder");
        }
        request
    }

    fn read(&mut self, arg: String, args: &mut Args) {
        match arg.as_str() {
            "--files" => self.add(args::lines(&args.value(&arg))),
            "--root" => self.root = Some(args.value(&arg).into()),
            "--out" => self.out = Some(args.value(&arg)),
            "--custom-rules" => self.rules.push(args.value(&arg).into()),
            _ => self.add(sources(&args.positional(arg))),
        }
    }

    fn add(&mut self, files: impl IntoIterator<Item = String>) {
        self.input = true;
        self.files.extend(files);
    }
}

fn compiled(rules: &[PathBuf]) -> Vec<Compiled> {
    let loaded = custom::load(rules);
    if let Some(problem) = loaded.problems.first() {
        fail(&problem.to_string());
    }
    loaded
        .rules
        .iter()
        .filter(|(_, r)| r.language == Language::Python)
        .map(|(_, r)| custom::rust::compile(r))
        .collect()
}

#[derive(Default)]
struct Report {
    findings: Vec<Value>,
    functions: Vec<Value>,
    classes: Map<String, Value>,
    imports: Map<String, Value>,
}

impl Report {
    fn add(&mut self, file: String, result: Result<Facts, String>) {
        match result {
            Ok(facts) => {
                self.findings.extend(facts.findings);
                self.functions.extend(facts.functions);
                self.classes.insert(file.clone(), facts.classes);
                self.imports.insert(file, Value::Array(facts.imports));
            }
            Err(problem) => self.skip(&file, &problem),
        }
    }

    fn skip(&mut self, file: &str, problem: &str) {
        let message = format!("Cannot analyze Python source. {problem}");
        let finding = report::finding(file, "rules-skipped", (1, 1), None, &message, Map::new());
        self.findings.push(finding);
    }

    fn written(self) -> Value {
        if matches!(report::Format::given(), report::Format::Sarif) {
            return report::sarif(&self.findings, &[]);
        }
        let mut extra = Map::new();
        extra.insert("functions".into(), Value::Array(self.functions));
        extra.insert("classes".into(), Value::Object(self.classes));
        extra.insert("imports".into(), Value::Object(self.imports));
        report::report("python", self.findings, &[], extra)
    }
}

pub fn run(arguments: &[String]) {
    let request = Request::of(arguments);
    let root = request.root.unwrap_or_else(|| PathBuf::from("."));
    let rules = compiled(&request.rules);
    let results: Vec<_> = request
        .files
        .par_iter()
        .map(|file| guard::file("python", file, || read(&root, file, &rules)).and_then(|v| v))
        .collect();
    let mut report = Report::default();
    for (file, result) in request.files.into_iter().zip(results) {
        report.add(file, result);
    }
    args::emit(request.out.as_deref(), &report.written().to_string());
}
