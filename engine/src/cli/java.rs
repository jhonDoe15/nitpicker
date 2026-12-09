//! The Java run (the default command): its arguments, the custom rules it loads and its report.
use super::args::{self, Args};
use crate::engine::{self, Language};
use crate::{custom, java};
use std::path::PathBuf;
use std::time::Instant;

pub fn run(rest: &[String]) {
    let mut arguments = Args::new("java", rest);
    let mut roots = Vec::new();
    let mut only: Option<Vec<String>> = None;
    let mut out: Option<String> = None;
    let mut min_tokens = 0usize;
    let mut dump = false;
    let mut file_list: Option<String> = None;
    let mut options = engine::Options::default();
    let mut custom_paths = Vec::new();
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
        custom::java::activate(custom_rules(&custom_paths, only.as_deref(), |language| language == custom::language::Language::Java));
        only = only.map(|ids| ids.into_iter().filter(|id| !id.starts_with("custom/")).collect());
    }
    if let Some(names) = only.take() {
        let ids: Vec<&'static str> = java::Java::built_in().iter().map(|rule| rule.id()).chain([java::XPATH_RULES]).collect();
        only = Some(java::selection::resolve(&names, &ids).unwrap_or_else(|unknown| args::fail(&format!("unknown rules: {}", unknown.join(", ")))));
    }
    let language = java::Java;
    if dump {
        let Some(path) = roots.first() else { args::fail("--dump needs a file") };
        let text = engine::source::read_text(path).unwrap_or_else(|| args::fail(&format!("cannot read {}", path.display())));
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&language.grammar()).expect("grammar");
        let parsed = language.grammar_text(&text).unwrap_or_else(|| text.clone());
        println!("{}", parser.parse(&parsed, None).expect("tree").root_node().to_sexp());
        return;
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
    let result = engine::runner::run(&files, &language, only.as_deref(), min_tokens, &options);
    let analyzed = started.elapsed();
    custom::java::write_stats();
    let mut report = serde_json::json!({
        "language": language.id(),
        "files": result.files,
        "lines": result.lines,
        "filesWithSyntaxErrors": result.parse_errors,
        "syntaxErrorFiles": result.broken_files,
        "findings": result.findings,
        "functions": result.functions,
        "duplicates": result.duplicates,
    });
    if !options.audit_calls.is_empty() {
        report["callAudit"] = java::errorprone::call_audit::counts();
    }
    args::emit(out.as_deref(), &serde_json::to_string(&report).expect("json"));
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
        loaded.problems.iter().for_each(|problem| eprintln!("{problem}"));
        std::process::exit(args::USAGE);
    }
    let missing: Vec<String> = named.iter().filter(|id| !loaded.rules.iter().any(|(_, rule)| rule.id == **id && runs(rule.language))).map(|id| format!("custom/{id}")).collect();
    if !missing.is_empty() {
        args::fail(&format!("unknown rules: {}", missing.join(", ")));
    }
    loaded.rules.into_iter().map(|(_, rule)| rule).filter(|rule| runs(rule.language) && (named.is_empty() || named.contains(&rule.id.as_str()))).collect()
}
