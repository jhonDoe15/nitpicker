//! The Java run (the default command): its arguments, the custom rules it loads and its report.
use super::args::{self, Args};
use crate::engine::report::{self, Reason};
use crate::engine::{self, Language};
use crate::{custom, java};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub mod requests;

/// What one Java call reads and where it writes its report.
#[derive(Default)]
pub struct Call {
    pub roots: Vec<PathBuf>,
    pub file_list: Option<String>,
    /// `--custom-rules-root`: the folder the custom rules' `files` globs are matched from.
    pub custom_root: Option<PathBuf>,
    pub out: Option<String>,
    pub min_tokens: usize,
    pub options: engine::Options,
}

/// Takes one argument of a call and its value; false when the argument is none of a call's.
pub fn call_argument(arguments: &mut Args, argument: &str, call: &mut Call) -> bool {
    let options = &mut call.options;
    match argument {
        "--out" => call.out = Some(arguments.value("--out")),
        "--custom-rules-root" => call.custom_root = Some(PathBuf::from(arguments.value("--custom-rules-root"))),
        "--duplicates" => call.min_tokens = arguments.number("--duplicates"),
        "--files" => call.file_list = Some(arguments.value("--files")),
        "--classpath" => options.classpath.extend(arguments.paths("--classpath")),
        "--module-path" => options.module_path.extend(arguments.paths("--module-path")),
        "--spotbugs-classpath" => options.spotbugs_classpath.get_or_insert_with(Vec::new).extend(arguments.paths("--spotbugs-classpath")),
        "--classes" => options.classes.extend(arguments.paths("--classes")),
        "--audit-calls" => options.audit_calls.extend(arguments.paths("--audit-calls")),
        "--lombok" => options.lombok = true,
        "--lombok-version" => options.lombok_version = Some(arguments.value("--lombok-version")),
        "--android-compatible" => options.android_compatible = true,
        "--test-only" => options.test_only = true,
        "--encoding" => options.encoding = engine::encoding::named(&arguments.value("--encoding")).unwrap_or_else(|problem| args::fail(&problem)),
        "--release" => options.release = Some(arguments.number("--release")),
        "--source" => {
            let level = arguments.value("--source");
            options.source = Some(level.trim_start_matches("1.").parse().unwrap_or_else(|_| args::fail(&format!("java: --source needs a Java level, not {level:?}"))));
        }
        _ => return false,
    }
    true
}

pub fn run(rest: &[String]) {
    if let Some((call, only)) = prepare(rest, engine::request::Request::from_settings()) {
        analyze(&call, only.as_deref(), report::Format::given());
    }
}

/// Reads the arguments of a `java` call whose request settings are `request`: the call and the rule ids it selects.
/// `None` after `--dump` printed a tree.
pub fn prepare(rest: &[String], request: engine::request::Request) -> Option<(Call, Option<Vec<String>>)> {
    let mut arguments = Args::new("java", rest);
    let mut call = Call::default();
    call.options.request = request;
    let mut only: Option<Vec<String>> = None;
    let mut dump = false;
    let mut custom_paths = Vec::new();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--rules" => only.get_or_insert_with(Vec::new).extend(arguments.value("--rules").split(',').filter(|name| !name.is_empty()).map(String::from)),
            "--custom-rules" => custom_paths.push(PathBuf::from(arguments.value("--custom-rules"))),
            "--dump" => dump = true,
            _ if call_argument(&mut arguments, &argument, &mut call) => {}
            _ => call.roots.push(PathBuf::from(arguments.positional(argument))),
        }
    }
    if !call.options.audit_calls.is_empty() {
        only = Some(vec!["_CallAudit".into()]);
    }
    if !custom_paths.is_empty() && !call.options.audit_calls.is_empty() {
        args::fail("--custom-rules does not go with --audit-calls");
    }
    let only = selected(only, &custom_paths, call.custom_root.as_deref(), &mut call.options.request);
    let language = java::Java;
    if dump {
        let Some(path) = call.roots.first() else { args::fail("--dump needs a file") };
        let text = engine::source::read_text(path).unwrap_or_else(|| args::fail(&format!("cannot read {}", path.display())));
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&language.grammar()).expect("grammar");
        let parsed = language.grammar_text(&text).unwrap_or_else(|| text.clone());
        println!("{}", parser.parse(&parsed, None).expect("tree").root_node().to_sexp());
        return None;
    }
    Some((call, only))
}

/// Activates the custom rules and resolves the names of `--rules` to the rule ids the runner selects; both go into the
/// request.
pub fn selected(only: Option<Vec<String>>, custom_paths: &[PathBuf], root: Option<&Path>, request: &mut engine::request::Request) -> Option<Vec<String>> {
    let mut only = only;
    if !custom_paths.is_empty() || only.iter().flatten().any(|name| name.starts_with("custom/")) {
        request.custom_java = Some(custom::java::activate(custom_rules(custom_paths, only.as_deref(), |language| language == custom::language::Language::Java), root.map(Path::to_path_buf)));
        only = only.map(|ids| ids.into_iter().filter(|id| !id.starts_with("custom/")).collect());
    }
    let names = only?;
    let ids: Vec<&'static str> = java::Java::built_in().iter().map(|rule| rule.id()).chain([java::XPATH_RULES]).collect();
    let (ids, named) = java::selection::resolve(&names, &ids, request).unwrap_or_else(|unknown| args::fail(&format!("unknown rules: {}", unknown.join(", "))));
    request.named = named;
    Some(ids)
}

/// The files of a call: its `--files` list, else the Java files under its roots.
pub fn files_of(call: &Call) -> Vec<PathBuf> {
    match &call.file_list {
        Some(list) => args::read(list).lines().map(PathBuf::from).collect(),
        None => {
            if let Some(missing) = call.roots.iter().find(|root| !root.exists()) {
                args::fail(&format!("{} does not exist", missing.display()));
            }
            engine::runner::collect_files(&call.roots, &java::Java)
        }
    }
}

/// Runs one call and writes its report; returns the files and findings it had.
pub fn analyze(call: &Call, only: Option<&[String]>, format: report::Format) -> (usize, usize) {
    let started = Instant::now();
    let files = files_of(call);
    let listed = started.elapsed();
    let result = engine::runner::run(&files, &java::Java, only, call.min_tokens, &call.options);
    write_report(call, &result, format, (started, listed))
}

/// Writes the report of a call's run and its timing line, counted from `started`, with `listed` spent listing the
/// files; returns the files and findings it had.
pub fn write_report(call: &Call, result: &engine::runner::RunResult, format: report::Format, (started, listed): (Instant, std::time::Duration)) -> (usize, usize) {
    let options = &call.options;
    let analyzed = started.elapsed();
    custom::java::write_stats(options.request.custom_java.as_deref());
    let call_audit = (!options.audit_calls.is_empty()).then(java::errorprone::call_audit::counts);
    args::emit(call.out.as_deref(), &serde_json::to_string(&java_report(result, call_audit, format)).expect("json"));
    eprintln!(
        "{} files, {} lines, {} findings, {} functions, {} duplicates; list {:.0} ms, analyze {:.0} ms, total {:.0} ms",
        result.files, result.lines, result.findings.len(), result.functions.len(), result.duplicates.len(),
        listed.as_secs_f64() * 1e3, (analyzed - listed).as_secs_f64() * 1e3, started.elapsed().as_secs_f64() * 1e3
    );
    (result.files, result.findings.len())
}

/// The rules of the rule files named by `--custom-rules`, narrowed to the `custom/<id>` names of `--rules` when it
/// names any. Stops the run when a file has a problem or `--rules` names a custom rule no file holds.
pub fn custom_rules(paths: &[PathBuf], only: Option<&[String]>, runs: fn(custom::language::Language) -> bool) -> Vec<custom::rule::Rule> {
    let named: Vec<&str> = only.into_iter().flatten().filter_map(|name| name.strip_prefix("custom/")).collect();
    if paths.is_empty() {
        args::fail("custom rules named without --custom-rules");
    }
    let loaded = custom::load(paths);
    if !loaded.problems.is_empty() {
        let (last, earlier) = loaded.problems.split_last().expect("a problem");
        earlier.iter().for_each(|problem| eprintln!("{problem}"));
        crate::engine::stop::stop(args::USAGE, &last.to_string());
    }
    let missing: Vec<String> = named.iter().filter(|id| !loaded.rules.iter().any(|(_, rule)| rule.id == **id && runs(rule.language))).map(|id| format!("custom/{id}")).collect();
    if !missing.is_empty() {
        args::fail(&format!("unknown rules: {}", missing.join(", ")));
    }
    loaded.rules.into_iter().map(|(_, rule)| rule).filter(|rule| runs(rule.language) && (named.is_empty() || named.contains(&rule.id.as_str()))).collect()
}

/// The `_HandBack` rows of a run: a rule not answered on a file, named by the row's message (several, comma-separated).
const HAND_BACK: &str = "_HandBack";

fn java_report(result: &engine::runner::RunResult, call_audit: Option<serde_json::Value>, format: report::Format) -> serde_json::Value {
    if format == report::Format::Legacy {
        let mut legacy = serde_json::json!({
            "language": "java",
            "files": result.files,
            "lines": result.lines,
            "filesWithSyntaxErrors": result.parse_errors,
            "syntaxErrorFiles": result.broken_files,
            "findings": result.findings,
            "functions": result.functions,
            "duplicates": result.duplicates,
        });
        if let Some(counts) = call_audit {
            legacy["callAudit"] = counts;
        }
        return legacy;
    }
    let mut hand_backs = report::HandBacks::default();
    for file in &result.broken_files {
        hand_backs.add(file, [report::EVERY_RULE.to_string()], Reason::Unparsed, None);
    }
    let mut findings = Vec::new();
    for found in &result.findings {
        if found.rule == HAND_BACK {
            hand_backs.add(&found.file, found.message.split(',').filter(|rule| !rule.is_empty()).map(String::from), Reason::NotAnswered, None);
            continue;
        }
        let mut data = serde_json::Map::new();
        if let Some(symbol) = &found.symbol {
            data.insert("symbol".into(), symbol.clone().into());
        }
        if let Some(priority) = found.priority {
            data.insert("priority".into(), priority.into());
        }
        if let Some(arguments) = &found.arguments {
            data.insert("arguments".into(), arguments.clone().into());
        }
        findings.push(report::finding(&found.file, &found.rule, (found.line, found.column), found.end, &found.message, data));
    }
    if format == report::Format::Sarif {
        return report::sarif(&findings, hand_backs.list());
    }
    let mut extra = serde_json::Map::new();
    extra.insert("language".into(), "java".into());
    extra.insert("files".into(), result.files.into());
    extra.insert("lines".into(), result.lines.into());
    extra.insert("functions".into(), serde_json::to_value(&result.functions).expect("json"));
    extra.insert("duplicates".into(), serde_json::to_value(&result.duplicates).expect("json"));
    if let Some(counts) = call_audit {
        extra.insert("callAudit".into(), counts);
    }
    report::report("java", findings, hand_backs.list(), extra)
}

/// `java-reuse --files <list> [--out <file>]`: the header line, then one JSON line per file with its near-duplicate
/// units, definitions and imports, or with `handBack` when the engine cannot read it.
pub fn reuse(rest: &[String]) {
    let started = Instant::now();
    let (files, out) = super::typescript::listed_files("java-reuse", rest);
    let mut sink = args::sink(out.as_deref());
    super::typescript::write_header(&mut sink, "java-reuse");
    java::reuse::write_facts(&files, &mut sink).unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
    drop(sink);
    eprintln!("{} files; {:.0} ms", files.len(), started.elapsed().as_secs_f64() * 1e3);
}
