//! The Java run (the default command): its arguments, the custom rules it loads and its report.
use super::args::{self, Args};
use crate::engine::report::{self, Reason};
use crate::engine::{self, Language};
use crate::{custom, java};
use std::path::PathBuf;
use std::time::Instant;

/// One `java` call, read from its arguments: what `engine::runner` runs and where its report goes.
pub struct Call {
    pub files: Vec<PathBuf>,
    pub only: Option<Vec<String>>,
    pub min_tokens: usize,
    pub options: engine::Options,
    out: Option<String>,
    format: report::Format,
    started: Instant,
    listed: std::time::Duration,
}

pub fn run(rest: &[String]) {
    if let Some(call) = prepare(rest, engine::request::Request::from_settings()) {
        let result = engine::runner::run(&call.files, &java::Java, call.only.as_deref(), call.min_tokens, &call.options);
        finish(&call, &result);
    }
}

/// Reads the arguments of a `java` call whose request settings are `request`; `None` after `--dump` printed a tree.
pub fn prepare(rest: &[String], request: engine::request::Request) -> Option<Call> {
    let mut arguments = Args::new("java", rest);
    let mut roots = Vec::new();
    let mut only: Option<Vec<String>> = None;
    let mut out: Option<String> = None;
    let mut min_tokens = 0usize;
    let mut dump = false;
    let mut file_list: Option<String> = None;
    let mut options = engine::Options { request, ..engine::Options::default() };
    let mut custom_paths = Vec::new();
    let format = report::Format::given();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--rules" => only.get_or_insert_with(Vec::new).extend(arguments.value("--rules").split(',').filter(|name| !name.is_empty()).map(String::from)),
            "--out" => out = Some(arguments.value("--out")),
            "--duplicates" => min_tokens = arguments.number("--duplicates"),
            "--files" => file_list = Some(arguments.value("--files")),
            "--custom-rules" => custom_paths.push(PathBuf::from(arguments.value("--custom-rules"))),
            "--dump" => dump = true,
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
            _ => roots.push(PathBuf::from(arguments.positional(argument))),
        }
    }
    if !options.audit_calls.is_empty() {
        only = Some(vec!["_CallAudit".into()]);
    }
    if !custom_paths.is_empty() && !options.audit_calls.is_empty() {
        args::fail("--custom-rules does not go with --audit-calls");
    }
    if !custom_paths.is_empty() || only.iter().flatten().any(|name| name.starts_with("custom/")) {
        options.request.custom_java = Some(custom::java::activate(custom_rules(&custom_paths, only.as_deref(), |language| language == custom::language::Language::Java)));
        only = only.map(|ids| ids.into_iter().filter(|id| !id.starts_with("custom/")).collect());
    }
    if let Some(names) = only.take() {
        let ids: Vec<&'static str> = java::Java::built_in().iter().map(|rule| rule.id()).chain([java::XPATH_RULES]).collect();
        let (ids, named) = java::selection::resolve(&names, &ids).unwrap_or_else(|unknown| args::fail(&format!("unknown rules: {}", unknown.join(", "))));
        (only, options.request.named) = (Some(ids), named);
    }
    let language = java::Java;
    if dump {
        let Some(path) = roots.first() else { args::fail("--dump needs a file") };
        let text = engine::source::read_text(path).unwrap_or_else(|| args::fail(&format!("cannot read {}", path.display())));
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&language.grammar()).expect("grammar");
        let parsed = language.grammar_text(&text).unwrap_or_else(|| text.clone());
        println!("{}", parser.parse(&parsed, None).expect("tree").root_node().to_sexp());
        return None;
    }
    let started = Instant::now();
    let files = match file_list {
        Some(list) => args::read(&list).lines().map(PathBuf::from).collect(),
        None => {
            if let Some(missing) = roots.iter().find(|root| !root.exists()) {
                args::fail(&format!("{} does not exist", missing.display()));
            }
            engine::runner::collect_files(&roots, &language)
        }
    };
    let listed = started.elapsed();
    Some(Call { files, only, min_tokens, options, out, format, started, listed })
}

/// Writes the report of a call's run and its timing line.
pub fn finish(call: &Call, result: &engine::runner::RunResult) {
    let (started, listed, options) = (call.started, call.listed, &call.options);
    let analyzed = started.elapsed();
    custom::java::write_stats(options.request.custom_java.as_deref());
    let call_audit = (!options.audit_calls.is_empty()).then(java::errorprone::call_audit::counts);
    args::emit(call.out.as_deref(), &serde_json::to_string(&java_report(result, call_audit, call.format)).expect("json"));
    eprintln!(
        "{} files, {} lines, {} findings, {} functions, {} duplicates; list {:.0} ms, analyze {:.0} ms, total {:.0} ms",
        result.files, result.lines, result.findings.len(), result.functions.len(), result.duplicates.len(),
        listed.as_secs_f64() * 1e3, (analyzed - listed).as_secs_f64() * 1e3, started.elapsed().as_secs_f64() * 1e3
    );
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
