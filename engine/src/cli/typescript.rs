//! The TypeScript subcommands' arguments and output.
use super::args::{self, Args};
use crate::engine::report::{self, Reason};
use crate::typescript;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Reads `--files <list> [--out <file>]`: each line of the list is the path to read, a tab, the path to report.
pub fn listed_files(command: &'static str, rest: &[String]) -> (Vec<(String, String)>, Option<String>) {
    let mut arguments = Args::new(command, rest);
    let (mut list, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let files = args::lines(&arguments.required(list, "--files"))
        .into_iter()
        .map(|line| match line.split_once('\t') {
            Some((path, display)) => (path.to_string(), display.to_string()),
            None => (line.clone(), line),
        })
        .collect();
    (files, out)
}

/// The arguments of a check that reads a whole project: `--project <folder> --files <list> --out <file>`.
pub struct ListedProject {
    pub out: String,
    pub project: PathBuf,
    /// The listed files that the check considers, relative to the project, sorted and each once.
    pub names: Vec<String>,
}

impl ListedProject {
    pub fn read(command: &'static str, rest: &[String], considered: impl Fn(&str) -> bool) -> ListedProject {
        ListedProject::read_with(command, rest, considered, |_, _| false)
    }

    /// Also takes the arguments that `own` knows: it reads their value and answers `true`.
    pub fn read_with(
        command: &'static str,
        rest: &[String],
        considered: impl Fn(&str) -> bool,
        mut own: impl FnMut(&str, &mut Args) -> bool,
    ) -> ListedProject {
        let mut arguments = Args::new(command, rest);
        let (mut out, mut project, mut files) = (None, None, None);
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--out" => out = Some(arguments.value("--out")),
                "--project" => project = Some(arguments.value("--project")),
                "--files" => files = Some(arguments.value("--files")),
                other if own(other, &mut arguments) => {}
                other => arguments.unknown(other),
            }
        }
        let out = arguments.required(out, "--out");
        let project = arguments.required(project, "--project");
        let list = arguments.required(files, "--files");
        let project = std::path::absolute(&project).unwrap_or_else(|_| project.clone().into());
        let listed = args::read(&list);
        let mut names: Vec<String> =
            listed.lines().map(|line| line.trim().replace('\\', "/")).filter(|name| considered(name)).collect();
        names.sort();
        names.dedup();
        ListedProject { out, project, names }
    }
}

/// How a file is reported: relative to the project, with forward slashes.
pub fn shown(file: &Path, project: &Path) -> String {
    file.strip_prefix(project).unwrap_or(file).to_string_lossy().replace('\\', "/")
}

/// `typescript-estree <file>`: the ESTree JSON of one file.
pub fn estree(rest: &[String]) {
    let [path] = rest else { args::fail("typescript-estree: needs one file") };
    let text = args::read(path);
    typescript::with_parsed(path, &text, |file| println!("{}", file.program.to_estree_json(true, true)));
}

/// `typescript-reuse --files <list> [--out <file>]`: the header line, then one JSON line per file with its
/// definitions, imports and exports, or with `handBack` when the engine cannot read it.
pub fn reuse(rest: &[String]) {
    let started = Instant::now();
    let (files, out) = listed_files("typescript-reuse", rest);
    let mut sink = args::sink(out.as_deref());
    write_header(&mut sink, "typescript-reuse");
    typescript::structure::reuse::write_facts(&files, &mut sink).unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
    drop(sink);
    eprintln!("{} files; {:.0} ms", files.len(), started.elapsed().as_secs_f64() * 1e3);
}

/// `typescript-imports --files <list> [--out <file>]`: the header line, then one JSON line per file with every module
/// it names, the file or workspace package source each one leads to (`path`), and the project file it resolves to
/// (`file`), if any; or with `handBack` when the engine cannot read the file.
pub fn imports(rest: &[String]) {
    let (files, out) = listed_files("typescript-imports", rest);
    let modules = typescript::resolve::Modules::shared();
    let mut sink = args::sink(out.as_deref());
    write_header(&mut sink, "typescript-imports");
    for (path, display) in &files {
        let file = std::path::Path::new(path);
        let imports = || -> Vec<_> {
            let entry = |source: &String| {
                let (path, project) = (modules.followed(source, file), modules.project_file(source, file));
                serde_json::json!({ "source": source, "path": path, "file": project })
            };
            modules.sources(file).iter().map(entry).collect()
        };
        let readable = || std::fs::metadata(file).map(|_| ()).map_err(|problem| problem.to_string());
        typescript::resolve::take_unread();
        let line = match readable().and_then(|()| crate::engine::guard::file("typescript-imports", display, imports)) {
            Ok(_) if let Some(unread) = typescript::resolve::take_unread() => {
                report::fact_hand_back_line(display, Reason::Unparsed, Some(&format!("cannot read {unread}")))
            }
            Ok(imports) => serde_json::json!({ "file": display, "imports": imports }),
            Err(reason) => report::fact_hand_back_line(display, Reason::Unparsed, Some(&reason)),
        };
        writeln!(sink, "{line}").unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
    }
}

/// Writes the header line of a command that writes JSON lines.
pub fn write_header(sink: &mut dyn Write, command: &str) {
    writeln!(sink, "{}", report::header(command)).unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
}

/// `typescript-structure --files <list> [--out <file>]`: function and class metrics of the listed files.
pub fn structure(rest: &[String]) {
    let started = Instant::now();
    let (files, out) = listed_files("typescript-structure", rest);
    let analysis = typescript::structure::analyze_files(&files);
    let hand_backs = analysis.unparsed.iter().map(|unparsed| report::fact_hand_back(&unparsed.file, Reason::Unparsed, Some(&unparsed.reason))).collect();
    let body = serde_json::json!({ "summary": analysis.summary, "functions": analysis.functions, "classes": analysis.classes });
    args::emit(out.as_deref(), &serde_json::to_string(&report::facts("typescript-structure", hand_backs, body)).expect("json"));
    eprintln!(
        "{} files, {} lines, {} functions, {} classes, {} unparsed; {:.0} ms",
        analysis.summary.files, analysis.summary.lines, analysis.summary.functions, analysis.summary.classes,
        analysis.unparsed.len(), started.elapsed().as_secs_f64() * 1e3
    );
}

/// `typescript-lint --files <list> [--rules <a,b>] [--out <file>] [--testing-library-utils-module <suffix>]
/// [--compiler <tsc of TypeScript 7> --project <tsconfig.json> [--server <address>] [--typed-sessions <n>]]`: each line
/// of the list is the path to read, the path to report and `key=value` settings for that file, tabs between them; a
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
/// file gets a `!types` row, and so does every file when the compiler's types are not available. With `--server`,
/// the run's shared compiler server runs the rules that ask about types, when one listens there and no custom rule
/// is given; otherwise up to `--typed-sessions` compilers of the call's own, 1 unless given, share the files out.
pub fn lint(rest: &[String]) {
    let mut arguments = Args::new("typescript-lint", rest);
    let (mut list, mut out, mut only) = (None, None, None::<Vec<String>>);
    let (mut compiler, mut project, mut server, mut sessions) = (None, None, None, 1);
    let mut custom_paths = Vec::new();
    let format = report::Format::given();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--compiler" => compiler = Some(PathBuf::from(arguments.value("--compiler"))),
            "--project" => project = Some(arguments.value("--project")),
            "--server" => server = Some(arguments.value("--server")),
            "--typed-sessions" => sessions = typescript::rules::typed::sessions::count(&arguments.value("--typed-sessions")).unwrap_or_else(|problem| args::fail(&format!("typescript-lint: {problem}"))),
            "--out" => out = Some(arguments.value("--out")),
            "--rules" => only.get_or_insert_with(Vec::new).extend(arguments.value("--rules").split(',').filter(|name| !name.is_empty()).map(String::from)),
            "--testing-library-utils-module" => {
                let module = arguments.value("--testing-library-utils-module");
                typescript::rules::testing_library::set_utils_module(Some(module).filter(|module| !module.is_empty()));
            }
            "--testing-library-scope" => typescript::rules::testing_library::set_scope_from_imports(),
            "--end-to-end-root" => typescript::rules::testing_library::scope::set_end_to_end_root(arguments.value("--end-to-end-root")),
            "--testing-library-upstream" => typescript::rules::testing_library::set_upstream_only(),
            "--custom-rules" => custom_paths.push(PathBuf::from(arguments.value("--custom-rules"))),
            other => arguments.unknown(other),
        }
    }
    let started = Instant::now();
    let files: Vec<typescript::rules::Listed> = args::lines(&arguments.required(list, "--files"))
        .into_iter()
        .map(|line| {
            let mut columns = line.split('\t').map(String::from);
            let path = columns.next().unwrap_or_default();
            let display = columns.next().unwrap_or_else(|| path.clone());
            typescript::rules::Listed { path, display, settings: columns.collect() }
        })
        .collect();
    if only.as_ref().is_some_and(Vec::is_empty) {
        args::fail("typescript-lint: --rules names no rule");
    }
    let unknown = only.as_deref().map(typescript::rules::unknown).unwrap_or_default();
    if !unknown.is_empty() {
        args::fail(&format!("unknown rules: {}", unknown.join(", ")));
    }
    if !custom_paths.is_empty() || only.iter().flatten().any(|name| name.starts_with("custom/")) {
        crate::custom::typescript::activate(super::java::custom_rules(&custom_paths, only.as_deref(), |language| matches!(language, crate::custom::language::Language::TypeScript | crate::custom::language::Language::JavaScript)));
    }
    let rules = typescript::rules::selected(only.as_deref());
    let custom = !custom_paths.is_empty() || only.iter().flatten().any(|name| name.starts_with("custom/"));
    let findings = match (compiler, project) {
        (Some(compiler), Some(project)) if rules.has_typed() => {
            let server = server.filter(|_| !custom);
            typescript::rules::lint_files_typed_by(&files, &rules, |typed| typescript::rules::typed::served::findings(typed, &rules, (&compiler, &project), (server.as_deref(), sessions)))
        }
        _ => typescript::rules::lint_files(&files, &rules, None),
    };
    let typed: Vec<String> = rules.names().iter().filter(|name| typescript::rules::typed::is_typed(name)).map(|name| name.to_string()).collect();
    let written = typescript::rules::written(&findings, |findings| {
        let written = match format {
            report::Format::Legacy => serde_json::Value::Array(findings.iter().map(legacy_row).collect()),
            format => lint_report(findings, &typed, format),
        };
        serde_json::to_string(&written).expect("json")
    });
    args::emit(out.as_deref(), &written);
    crate::custom::typescript::write_stats();
    eprintln!("{} files, {} rules, {} findings; {:.0} ms", files.len(), rules.len(), findings.len(), started.elapsed().as_secs_f64() * 1e3);
}

fn types_unavailable(error: impl std::fmt::Display) -> ! {
    eprintln!("types unavailable: {error}");
    std::process::exit(args::HANDED_BACK);
}

/// `typescript-typed --compiler <tsc of TypeScript 7> --project <tsconfig.json> --checks <name,name> [--all-reads] [--out <file>] [--server <address>]`:
/// the checks that need types, all against one session of the compiler's API server. With `--server`, the
/// run's shared server answers, when one listens there.
pub fn typed(rest: &[String]) {
    use typescript::typed::serve;
    let request = serve::parse(rest).unwrap_or_else(|error| args::fail(&format!("typescript-typed: {error}")));
    let compiler = request.compiler.clone().unwrap_or_else(|| args::fail("typescript-typed: --compiler is required"));
    let project = request.project.clone().unwrap_or_else(|| args::fail("typescript-typed: --project is required"));
    if request.checks.iter().any(|name| name == "dump-trees") {
        let out = request.out.clone().unwrap_or_else(|| args::fail("typescript-typed: --out is required"));
        let text = typescript::typed::dump_trees(&compiler, &project).unwrap_or_else(|error| types_unavailable(error));
        args::write(&out, &text);
        return;
    }
    if let Some(unknown) = request.checks.iter().find(|name| !typescript::typed::CHECKS.contains(&name.as_str())) {
        args::fail(&format!("unknown check {unknown}; known: {}", typescript::typed::CHECKS.join(", ")));
    }
    let served = request.server.as_deref().filter(|_| request.out.is_some()).and_then(|address| serve::forward(address, &request).ok());
    let answer = served.unwrap_or_else(|| serve::answer(&request, &mut None));
    if let Some(report) = &answer.report {
        println!("{report}");
    }
    eprintln!("{}", answer.stderr);
    if answer.status != 0 {
        std::process::exit(answer.status);
    }
}

/// `typescript-typed-serve`: answers `typescript-typed` calls, one JSON line each on standard input, on one
/// compiler server until the input ends.
pub fn typed_serve(rest: &[String]) {
    if let Some(argument) = rest.first() {
        Args::new("typescript-typed-serve", rest).unknown(argument);
    }
    typescript::typed::serve::serve(std::io::stdin().lock(), std::io::stdout()).expect("typed server pipe");
}

/// `typescript-type-replay --compiler <tsc> --project <tsconfig.json> --questions <jsonl> --kinds <json> [--out <jsonl>]`:
/// asks the compiler the recorded questions and counts the answers that match the recorded ones.
pub fn type_replay(rest: &[String]) {
    let mut arguments = Args::new("typescript-type-replay", rest);
    let mut named = std::collections::HashMap::new();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--compiler" | "--project" | "--questions" | "--kinds" | "--out" => {
                let value = arguments.value(&argument);
                named.insert(argument, value);
            }
            other => arguments.unknown(other),
        }
    }
    let mut take = |flag: &str| arguments.required(named.remove(flag), flag);
    let (compiler, project, questions, kinds) = (take("--compiler"), take("--project"), take("--questions"), take("--kinds"));
    let out = named.remove("--out");
    let tallies = typescript::typed::replay::run(std::path::Path::new(&compiler), &project, &questions, &kinds, out.as_deref()).unwrap_or_else(|error| args::fail(&error.to_string()));
    println!("{}", serde_json::to_string_pretty(&tallies).expect("json"));
}

fn legacy_row(reported: &typescript::rules::Reported) -> serde_json::Value {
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
}

/// The report of a lint run: a `!parse` row hands the file back, a `!types` row the rules that need types on it, a
/// `_HandBack` row the rules its message names.
fn lint_report(findings: &[typescript::rules::Reported], typed: &[String], format: report::Format) -> serde_json::Value {
    let mut hand_backs = report::HandBacks::default();
    let mut listed = Vec::new();
    for reported in findings {
        let found = &reported.finding;
        match found.rule.as_str() {
            "!parse" => hand_backs.add(&found.file, [report::EVERY_RULE.to_string()], Reason::Unparsed, Some(found.message.clone())),
            "_HandBack" => {
                let rules = found.message.split(',').filter(|rule| !rule.is_empty()).map(String::from);
                hand_backs.add(&found.file, rules, Reason::NotAnswered, None);
            }
            "!types" => {
                let rules = if typed.is_empty() { vec![report::EVERY_RULE.to_string()] } else { typed.to_vec() };
                hand_backs.add(&found.file, rules, Reason::NoTypes, Some(found.message.clone()));
            }
            _ => {
                let mut data = serde_json::Map::new();
                if !reported.conditions.is_empty() {
                    data.insert("conditions".into(), serde_json::json!(reported.conditions.iter().map(|(kind, value)| [kind, value]).collect::<Vec<_>>()));
                }
                let [fix, suggestions] = typescript::rules::support::fixes::cells(&reported.offered);
                if !fix.is_null() {
                    data.insert("fix".into(), fix);
                }
                if !suggestions.is_null() {
                    data.insert("suggestions".into(), suggestions);
                }
                listed.push(report::finding(&found.file, &found.rule, (found.line, found.column), reported.end, &found.message, data));
            }
        }
    }
    match format {
        report::Format::Sarif => report::sarif(&listed, hand_backs.list()),
        _ => report::report("typescript-lint", listed, hand_backs.list(), serde_json::Map::new()),
    }
}
