//! `rust`: the findings, metrics and duplicates of the listed files.
use super::{Given, depth, given, imports, listed};
use crate::cli::args;
use crate::engine;
use crate::engine::report::{self, Reason};
use crate::engine::runner::RunResult;
use crate::rust::context::Listed;
use crate::rust::test_modules::TestModules;
use crate::rust::{Rust, Settings};
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// The rules a run names, and the custom rules it loads.
struct Rules {
    named: Vec<String>,
    custom_paths: Vec<PathBuf>,
}

impl Rules {
    fn of(given: &Given) -> Rules {
        let names = given.values("--rules").flat_map(|value| value.split(','));
        let named: Vec<String> = names.filter(|name| !name.is_empty()).map(String::from).collect();
        let built_in = crate::rust::rules::ids();
        let is_known = |name: &String| name.starts_with("custom/") || built_in.contains(&name.as_str());
        if let Some(unknown) = named.iter().find(|name| !is_known(name)) {
            args::fail(&format!("unknown rules: {unknown} (built-in: {})", built_in.join(", ")));
        }
        Rules {
            named,
            custom_paths: given.values("--custom-rules").map(PathBuf::from).collect(),
        }
    }

    fn only(&self) -> Option<&[String]> {
        (!self.named.is_empty()).then_some(&self.named)
    }

    fn activate_custom(&self) {
        let custom = self.named.iter().filter(|name| name.starts_with("custom/"));
        let custom: Vec<String> = custom.cloned().collect();
        if self.named.is_empty() && !self.custom_paths.is_empty() || !custom.is_empty() {
            let only = self.only().map(|_| custom.as_slice());
            crate::custom::rust::activate(crate::cli::java::custom_rules(&self.custom_paths, only, |language| {
                language == crate::custom::language::Language::Rust
            }));
        }
    }
}

/// The facts of the whole crate that a run asks for besides the findings.
#[derive(Clone, Copy)]
struct Facts {
    depth: bool,
    imports: bool,
}

struct Read {
    files: Vec<Listed>,
    tests: Arc<TestModules>,
    result: RunResult,
}

/// The path a file read at `path` is reported under.
fn shown(given: &Given, path: &str) -> String {
    let file = given.files.iter().find(|(read, _)| read == path);
    file.map_or_else(|| path.to_string(), |(_, shown)| shown.clone())
}

impl Read {
    fn facts(&self, given: &Given, asked: Facts) -> Map<String, Value> {
        let result = &self.result;
        let functions: Vec<_> = result
            .functions
            .iter()
            .map(|function| engine::FunctionMetric {
                file: shown(given, &function.file),
                ..function.clone()
            })
            .collect();
        let place = |(file, line): &(String, u32)| json!([shown(given, file), line]);
        let duplicates: Vec<Value> = result
            .duplicates
            .iter()
            .map(|same| json!({ "tokens": same.tokens, "first": place(&same.first), "second": place(&same.second) }))
            .collect();
        let mut facts = Map::new();
        facts.insert("language".into(), "rust".into());
        facts.insert("files".into(), result.files.into());
        facts.insert("lines".into(), result.lines.into());
        facts.insert("functions".into(), json!(functions));
        facts.insert("duplicates".into(), duplicates.into());
        if asked.depth {
            facts.insert("depth".into(), json!(depth(&self.files, &self.tests)));
            let (design, repeats) = crate::rust::design::facts(&self.files, &self.tests);
            facts.insert("design".into(), json!(design));
            facts.insert("repeats".into(), repeats.into());
        }
        if asked.imports {
            let (rows, modules) = imports(&self.files, &self.tests);
            facts.insert("imports".into(), rows.into());
            facts.insert("modules".into(), modules.into());
        }
        facts
    }
}

fn read(given: &Given, rules: &Rules) -> Read {
    let duplicates = given.values("--duplicates").last().map_or(0, |value| {
        let number = value.parse();
        number.unwrap_or_else(|_| args::fail(&format!("rust: --duplicates needs a number, not {value:?}")))
    });
    rules.activate_custom();
    let paths: Vec<PathBuf> = given.files.iter().map(|(path, _)| PathBuf::from(path)).collect();
    let files = listed(&given.files);
    let tests = Arc::new(TestModules::of(&files));
    let mut options = engine::Options::default();
    options.language_mut::<Settings>().tests = tests.clone();
    let only = rules.only();
    let mut result = engine::runner::run_read(&paths, &Rust, only, duplicates, &options, |at| files[at].file());
    withhold_partial(&mut result);
    Read { files, tests, result }
}

/// With a file unread, a rule that concludes from all files together may miss the fact that would have kept it
/// quiet, so what it concluded does not stand. Marks (`_` names) stay, as each only hides another tool's finding,
/// and so does the unused-item rule, which looks for uses in the text of every file.
fn withhold_partial(result: &mut RunResult) {
    let concluded = &result.concluded;
    result.findings.retain(|found| {
        found.rule.starts_with('_') || found.rule == "no-unused-public-item" || !concluded.contains(found)
    });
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
    let asked = Facts {
        depth: rest.iter().any(|argument| argument == "--depth"),
        imports: rest.iter().any(|argument| argument == "--imports"),
    };
    rest.retain(|argument| argument != "--depth" && argument != "--imports");
    let given = given("rust", &rest, &["--custom-rules", "--rules", "--duplicates"]);
    let read = read(&given, &Rules::of(&given));
    let result = &read.result;
    let format = report::Format::given();
    let mut hand_backs = report::HandBacks::default();
    for file in &result.broken_files {
        let every = [report::EVERY_RULE.to_string()];
        hand_backs.add(&shown(&given, file), every, Reason::Unparsed, None);
    }
    let finding = |found: &engine::finding::Finding| {
        let (file, at) = (shown(&given, &found.file), (found.line, found.column));
        report::finding(&file, &found.rule, at, None, &found.message, Map::new())
    };
    let findings: Vec<Value> = result.findings.iter().map(finding).collect();
    let value = if format == report::Format::Sarif {
        report::sarif(&findings, hand_backs.list())
    } else {
        report::report("rust", findings, hand_backs.list(), read.facts(&given, asked))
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
