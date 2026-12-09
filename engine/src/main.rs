mod custom;
mod engine;
mod java;
mod near;
mod typescript;

use engine::Language;
use std::path::PathBuf;
use std::time::Instant;

/// The allocator of musl, which the packaged Linux binaries link, is many times slower when threads allocate at
/// once; this one is not.
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let args = engine::guard::start(std::env::args().skip(1).collect()).unwrap_or_else(|problem| fail(&problem));
    let work = std::thread::Builder::new().stack_size(engine::guard::STACK).spawn(move || run(args));
    if work.map_err(|problem| fail(&format!("no work thread: {problem}"))).and_then(|work| work.join()).is_err() {
        std::process::exit(101);
    }
}

fn run(args: Vec<String>) {
    if args.first().map(String::as_str) == Some("typescript-estree") {
        let text = std::fs::read_to_string(&args[1]).expect("file");
        typescript::with_parsed(&args[1], &text, |file| println!("{}", file.program.to_estree_json(true, true)));
        return;
    }
    if args.first().map(String::as_str) == Some("check-rules") {
        custom::check_rules(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("tree") {
        custom::printer::print_tree(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("test-rules") {
        custom::examples::test_rules(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-lint") {
        typescript_lint(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-imports") {
        typescript_imports(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-import-extract") {
        typescript::imports::run(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-gather-sources") {
        typescript::imports::gather::run(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-knip-plugins") {
        typescript::knip::run(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-knip-script-inputs") {
        typescript::knip::scripts::run_lines();
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-knip-load") {
        typescript::knip::configs::load_lines();
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-reuse") {
        typescript_reuse(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-typed") {
        typescript_typed(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-type-replay") {
        typescript_type_replay(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("near-duplicate-search") {
        near::near_duplicate_search(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("checkstyle-javadoc-trees") {
        java::checkstyle::dump(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("cpd") {
        java::cpd::run(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("java-structure") {
        java::structure::run(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("bytecode-dump") {
        java::bytecode::dump::run(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("effects") {
        java::effects::run(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("spring-arch") {
        java::spring_arch::run(&args[1..]);
        return;
    }
    if args.first().map(String::as_str) == Some("typescript-structure") {
        typescript_structure(&args[1..]);
        return;
    }
    let mut roots = Vec::new();
    let mut only: Option<Vec<String>> = None;
    let mut out: Option<String> = None;
    let mut min_tokens = 0usize;
    let mut dump = false;
    let mut file_list: Option<String> = None;
    let mut options = engine::Options::default();
    let mut custom_paths = Vec::new();
    let mut index = 0;
    let value = |at: usize| match args.get(at) {
        Some(value) => value.clone(),
        None => fail(&format!("{} needs a value", args[at - 1])),
    };
    while index < args.len() {
        match args[index].as_str() {
            "--rules" => { index += 1; only = Some(value(index).split(',').map(String::from).collect()); }
            "--out" => { index += 1; out = Some(value(index)); }
            "--duplicates" => {
                index += 1;
                min_tokens = value(index).parse().unwrap_or_else(|_| fail("--duplicates needs a token count"));
            }
            "--files" => { index += 1; file_list = Some(value(index)); }
            "--custom-rules" => { index += 1; custom_paths.push(PathBuf::from(value(index))); }
            "--dump" => dump = true,
            "--classpath" | "--module-path" => {
                index += 1;
                value(index);
                let listed = std::fs::read_to_string(&args[index]).unwrap_or_else(|_| args[index].clone());
                let entries = listed.split(['\n', ':']).filter(|entry| !entry.trim().is_empty()).map(|entry| PathBuf::from(entry.trim()));
                if args[index - 1] == "--classpath" { options.classpath.extend(entries) } else { options.module_path.extend(entries) }
            }
            "--spotbugs-classpath" => {
                index += 1;
                value(index);
                let listed = std::fs::read_to_string(&args[index]).unwrap_or_else(|_| args[index].clone());
                let entries = listed.split(['\n', ':']).filter(|entry| !entry.trim().is_empty()).map(|entry| PathBuf::from(entry.trim()));
                options.spotbugs_classpath.get_or_insert_with(Vec::new).extend(entries);
            }
            "--classes" => {
                index += 1;
                value(index);
                let listed = std::fs::read_to_string(&args[index]).unwrap_or_else(|_| args[index].clone());
                options.classes.extend(listed.split(['\n', ':']).filter(|entry| !entry.trim().is_empty()).map(|entry| PathBuf::from(entry.trim())));
            }
            "--audit-calls" => {
                index += 1;
                value(index);
                let listed = std::fs::read_to_string(&args[index]).unwrap_or_else(|_| args[index].clone());
                options.audit_calls.extend(listed.split(['\n', ':']).filter(|entry| !entry.trim().is_empty()).map(|entry| PathBuf::from(entry.trim())));
            }
            "--lombok" => options.lombok = true,
            "--android-compatible" => options.android_compatible = true,
            "--test-only" => options.test_only = true,
            "--encoding" => {
                index += 1;
                options.encoding = engine::encoding::named(&value(index)).unwrap_or_else(|problem| fail(&problem));
            }
            "--release" => { index += 1; options.release = Some(args[index].parse().expect("release number")); }
            "--source" => { index += 1; options.source = Some(value(index).trim_start_matches("1.").parse().expect("source level")); }
            other => roots.push(PathBuf::from(other)),
        }
        index += 1;
    }
    if !options.audit_calls.is_empty() {
        only = Some(vec!["_CallAudit".into()]);
    }
    if !custom_paths.is_empty() && !options.audit_calls.is_empty() {
        fail("--custom-rules does not go with --audit-calls");
    }
    if !custom_paths.is_empty() || only.iter().flatten().any(|name| name.starts_with("custom/")) {
        custom::java::activate(custom_rules(&custom_paths, only.as_deref(), |language| language == custom::language::Language::Java));
        only = only.map(|ids| ids.into_iter().filter(|id| !id.starts_with("custom/")).collect());
    }
    let language = java::Java;
    if dump {
        let Some(path) = roots.first() else { fail("--dump needs a file") };
        let text = engine::source::read_text(path).unwrap_or_else(|| fail(&format!("cannot read {}", path.display())));
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&language.grammar()).expect("grammar");
        let parsed = language.grammar_text(&text).unwrap_or_else(|| text.clone());
        println!("{}", parser.parse(&parsed, None).expect("tree").root_node().to_sexp());
        return;
    }
    let started = Instant::now();
    let files = match file_list {
        Some(list) => std::fs::read_to_string(&list).unwrap_or_else(|_| fail(&format!("cannot read {list}"))).lines().map(PathBuf::from).collect(),
        None => {
            if let Some(missing) = roots.iter().find(|root| !root.exists()) {
                fail(&format!("{} does not exist", missing.display()));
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
    let text = serde_json::to_string(&report).expect("json");
    match out {
        Some(path) => std::fs::write(path, text).expect("write"),
        None => println!("{text}"),
    }
    eprintln!(
        "{} files, {} lines, {} findings, {} functions, {} duplicates; list {:.0} ms, analyze {:.0} ms, total {:.0} ms",
        result.files, result.lines, result.findings.len(), result.functions.len(), result.duplicates.len(),
        listed.as_secs_f64() * 1e3, (analyzed - listed).as_secs_f64() * 1e3, started.elapsed().as_secs_f64() * 1e3
    );
}

/// The rules of the rule files named by `--custom-rules`, narrowed to the `custom/<id>` names of `--rules` when it
/// names any. Stops the run when a file has a problem or `--rules` names a custom rule no file holds.
fn custom_rules(paths: &[PathBuf], only: Option<&[String]>, runs: fn(custom::language::Language) -> bool) -> Vec<custom::rule::Rule> {
    let named: Vec<&str> = only.into_iter().flatten().filter_map(|name| name.strip_prefix("custom/")).collect();
    if paths.is_empty() {
        eprintln!("custom rules named without --custom-rules");
        std::process::exit(2);
    }
    let loaded = custom::load(paths);
    if !loaded.problems.is_empty() {
        loaded.problems.iter().for_each(|problem| eprintln!("{problem}"));
        std::process::exit(2);
    }
    let missing: Vec<String> = named.iter().filter(|id| !loaded.rules.iter().any(|(_, rule)| rule.id == **id && runs(rule.language))).map(|id| format!("custom/{id}")).collect();
    if !missing.is_empty() {
        eprintln!("unknown rules: {}", missing.join(", "));
        std::process::exit(2);
    }
    loaded.rules.into_iter().map(|(_, rule)| rule).filter(|rule| runs(rule.language) && (named.is_empty() || named.contains(&rule.id.as_str()))).collect()
}

fn fail(problem: &str) -> ! {
    eprintln!("nitpicker-engine: {problem}");
    std::process::exit(2)
}

/// Reads `--files <list> [--out <file>]`: each line of the list is the path to read, a tab, the path to report.
fn listed_files(args: &[String]) -> (Vec<(String, String)>, Option<String>) {
    let mut list: Option<&String> = None;
    let mut out: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--files" => { index += 1; list = Some(&args[index]); }
            "--out" => { index += 1; out = Some(args[index].clone()); }
            other => panic!("unknown argument {other}"),
        }
        index += 1;
    }
    let files = std::fs::read_to_string(list.expect("--files"))
        .expect("list")
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| match line.split_once('\t') {
            Some((path, display)) => (path.to_string(), display.to_string()),
            None => (line.to_string(), line.to_string()),
        })
        .collect();
    (files, out)
}

/// `typescript-reuse --files <list> [--out <file>]`: one JSON line per file with its definitions, imports and exports.
fn typescript_reuse(args: &[String]) {
    let started = Instant::now();
    let (files, out) = listed_files(args);
    let mut sink: Box<dyn std::io::Write> = match out {
        Some(path) => Box::new(std::io::BufWriter::new(std::fs::File::create(path).expect("create"))),
        None => Box::new(std::io::BufWriter::new(std::io::stdout().lock())),
    };
    typescript::structure::reuse::write_facts(&files, &mut sink).expect("write");
    drop(sink);
    eprintln!("{} files; {:.0} ms", files.len(), started.elapsed().as_secs_f64() * 1e3);
}

/// `typescript-imports --files <list> [--out <file>]`: one JSON line per file with every module it names and the
/// project file each one resolves to, if any.
fn typescript_imports(args: &[String]) {
    let (files, out) = listed_files(args);
    let modules = typescript::resolve::Modules::shared();
    let mut sink: Box<dyn std::io::Write> = match out {
        Some(path) => Box::new(std::io::BufWriter::new(std::fs::File::create(path).expect("create"))),
        None => Box::new(std::io::BufWriter::new(std::io::stdout().lock())),
    };
    for (path, display) in &files {
        let file = std::path::Path::new(path);
        let imports = || -> Vec<_> {
            modules.sources(file).iter().map(|source| serde_json::json!({ "source": source, "path": modules.followed(source, file) })).collect()
        };
        let line = match engine::guard::file("typescript-imports", display, imports) {
            Ok(imports) => serde_json::json!({ "file": display, "imports": imports }),
            Err(reason) => serde_json::json!({ "file": display, "unread": reason }),
        };
        writeln!(sink, "{line}").expect("write");
    }
}

/// `typescript-structure --files <list> [--out <file>]`: function and class metrics of the listed files.
fn typescript_structure(args: &[String]) {
    let started = Instant::now();
    let (files, out) = listed_files(args);
    let analysis = typescript::structure::analyze_files(&files);
    let text = serde_json::to_string(&analysis).expect("json");
    match out {
        Some(path) => std::fs::write(path, text).expect("write"),
        None => println!("{text}"),
    }
    eprintln!(
        "{} files, {} lines, {} functions, {} classes, {} unparsed; {:.0} ms",
        analysis.summary.files, analysis.summary.lines, analysis.summary.functions, analysis.summary.classes,
        analysis.unparsed.len(), started.elapsed().as_secs_f64() * 1e3
    );
}

/// `typescript-lint --files <list> [--rules <a,b>] [--out <file>] [--testing-library-utils-module <suffix>]
/// [--compiler <tsc of TypeScript 7> --project <tsconfig.json>]`: each line of
/// the list is the path to read, the path to report and `key=value` settings for that file, tabs between them; a
/// setting `<rule>.<fact>=<answer>` is a fact the caller worked out for that rule and file from its options. The
/// module suffix is `test-utils` unless given, and empty for none; `testing-library/utils-module=<suffix>` sets it for
/// one file and `testing-library/scope=off` leaves the file to no testing-library rule.
/// `testing-library/fallback-utils-module=<suffix>` is the module for a file under `--testing-library-scope` that
/// reaches no helper through its imports (empty for none); the scope check stays on.
/// A row of the output is file, rule, line, column and message, then the end line and column of a reported range (null
/// for a point), then, when the finding holds only if the caller agrees, the `[kind, value]` questions to ask.
/// `--testing-library-scope` has the engine decide both for every file without such settings, by following the file's
/// imports as the preset does; `--end-to-end-root <folder>` names the folder of browser tests for that decision.
/// Rules that ask about types run only with `--compiler` and `--project`, on the files of that program; every other
/// file gets a `!types` row, and so does every file when the compiler's types are not available.
fn typescript_lint(args: &[String]) {
    let (mut list, mut out, mut only) = (None, None, None::<Vec<String>>);
    let (mut compiler, mut project) = (None, None);
    let mut custom_paths = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--files" => { index += 1; list = Some(&args[index]); }
            "--compiler" => { index += 1; compiler = Some(PathBuf::from(&args[index])); }
            "--project" => { index += 1; project = Some(args[index].clone()); }
            "--out" => { index += 1; out = Some(&args[index]); }
            "--rules" => { index += 1; only = Some(args[index].split(',').map(String::from).collect()); }
            "--testing-library-utils-module" => {
                index += 1;
                typescript::rules::testing_library::set_utils_module(Some(args[index].clone()).filter(|module| !module.is_empty()));
            }
            "--testing-library-scope" => typescript::rules::testing_library::set_scope_from_imports(),
            "--end-to-end-root" => { index += 1; typescript::rules::testing_library::scope::set_end_to_end_root(args[index].clone()); }
            "--testing-library-upstream" => typescript::rules::testing_library::set_upstream_only(),
            "--custom-rules" => { index += 1; custom_paths.push(PathBuf::from(&args[index])); }
            other => panic!("unknown argument {other}"),
        }
        index += 1;
    }
    let started = Instant::now();
    let files: Vec<typescript::rules::Listed> = std::fs::read_to_string(list.expect("--files"))
        .expect("list")
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut columns = line.split('\t').map(String::from);
            let path = columns.next().unwrap_or_default();
            let display = columns.next().unwrap_or_else(|| path.clone());
            typescript::rules::Listed { path, display, settings: columns.collect() }
        })
        .collect();
    let unknown = only.as_deref().map(typescript::rules::unknown).unwrap_or_default();
    if !unknown.is_empty() {
        eprintln!("unknown rules: {}", unknown.join(", "));
        std::process::exit(2);
    }
    if !custom_paths.is_empty() || only.iter().flatten().any(|name| name.starts_with("custom/")) {
        custom::typescript::activate(custom_rules(&custom_paths, only.as_deref(), |language| language != custom::language::Language::Java));
    }
    let rules = typescript::rules::selected(only.as_deref());
    let types = match (compiler, project) {
        (Some(compiler), Some(project)) if rules.has_typed() => typescript::rules::typed::types::Types::open(&compiler, &project)
            .map_err(|reason| eprintln!("types unavailable: {reason}"))
            .ok(),
        _ => None,
    };
    let findings = typescript::rules::lint_files(&files, &rules, types);
    let rows: Vec<_> = findings
        .iter()
        .map(|reported| {
            let found = &reported.finding;
            let mut row = vec![found.file.clone().into(), found.rule.clone().into(), found.line.into(), found.column.into(), found.message.clone().into()];
            let end = reported.end.map_or([serde_json::Value::Null, serde_json::Value::Null], |(line, column)| [line.into(), column.into()]);
            let conditions = match reported.conditions.is_empty() {
                true => serde_json::Value::Null,
                false => serde_json::json!(reported.conditions.iter().map(|(kind, value)| [kind, value]).collect::<Vec<_>>()),
            };
            row.extend(end.into_iter().chain([conditions]).chain(typescript::rules::support::fixes::cells(&reported.offered)));
            while row.last().is_some_and(serde_json::Value::is_null) {
                row.pop();
            }
            serde_json::Value::Array(row)
        })
        .collect();
    let text = serde_json::to_string(&rows).expect("json");
    match out {
        Some(path) => std::fs::write(path, text).expect("write"),
        None => println!("{text}"),
    }
    custom::typescript::write_stats();
    eprintln!("{} files, {} rules, {} findings; {:.0} ms", files.len(), rules.len(), findings.len(), started.elapsed().as_secs_f64() * 1e3);
}

/// Exit status of `typescript-typed` when the compiler's types are not available: the binary is missing, its
/// version is not supported, or the server failed. The caller runs its own check instead.
const TYPES_UNAVAILABLE: i32 = 3;

/// `typescript-typed --compiler <tsc of TypeScript 7> --project <tsconfig.json> --checks <name,name> [--all-reads] [--out <file>]`:
/// the checks that need types, all against one session of the compiler's API server.
fn typescript_typed(args: &[String]) {
    let started = Instant::now();
    let mut compiler = None;
    let mut project = None;
    let mut out = None;
    let mut checks: Vec<String> = Vec::new();
    let mut options = typescript::typed::Options::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--compiler" => { index += 1; compiler = Some(PathBuf::from(&args[index])); }
            "--project" => { index += 1; project = Some(args[index].clone()); }
            "--checks" => { index += 1; checks = args[index].split(',').filter(|name| !name.is_empty()).map(String::from).collect(); }
            "--out" => { index += 1; out = Some(args[index].clone()); }
            "--all-reads" => options.all_reads = true,
            "--input" => {
                index += 1;
                let (check, file) = args[index].split_once('=').expect("--input <check>=<file>");
                options.inputs.insert(check.to_string(), file.to_string());
            }
            other => panic!("unknown argument {other}"),
        }
        index += 1;
    }
    if checks.iter().any(|name| name == "dump-trees") {
        let text = typescript::typed::dump_trees(&compiler.expect("--compiler"), &project.expect("--project")).unwrap_or_else(|error| {
            eprintln!("types unavailable: {error}");
            std::process::exit(TYPES_UNAVAILABLE);
        });
        std::fs::write(out.expect("--out"), text).expect("write");
        return;
    }
    if let Some(unknown) = checks.iter().find(|name| !typescript::typed::CHECKS.contains(&name.as_str())) {
        eprintln!("unknown check {unknown}; known: {}", typescript::typed::CHECKS.join(", "));
        std::process::exit(2);
    }
    let report = typescript::typed::run(&compiler.expect("--compiler"), &project.expect("--project"), &checks, &options).unwrap_or_else(|error| {
        eprintln!("types unavailable: {error}");
        std::process::exit(TYPES_UNAVAILABLE);
    });
    let text = serde_json::to_string(&report).expect("json");
    match out {
        Some(path) => std::fs::write(path, text).expect("write"),
        None => println!("{text}"),
    }
    eprintln!("{} checks; {:.0} ms; {}", checks.len(), started.elapsed().as_secs_f64() * 1e3, report["session"]);
}

/// `typescript-type-replay --compiler <tsc> --project <tsconfig.json> --questions <jsonl> --kinds <json> [--out <jsonl>]`:
/// asks the compiler the recorded questions and counts the answers that match the recorded ones.
fn typescript_type_replay(args: &[String]) {
    let mut named = std::collections::HashMap::new();
    for pair in args.chunks(2) {
        named.insert(pair[0].as_str(), pair[1].clone());
    }
    let tallies = typescript::typed::replay::run(std::path::Path::new(&named["--compiler"]), &named["--project"], &named["--questions"], &named["--kinds"], named.get("--out").map(String::as_str)).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });
    println!("{}", serde_json::to_string_pretty(&tallies).expect("json"));
}
