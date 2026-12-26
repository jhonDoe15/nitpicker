//! `typescript-lint`: runs the TypeScript rules on the listed files.
use super::super::java::custom_rules;
use crate::cli::args::{self, Args};
use crate::engine::report::{self, Reason};
use crate::typescript;
use crate::typescript::rules::testing_library;
use std::path::PathBuf;
use std::time::Instant;

struct Asked {
    list: String,
    out: Option<String>,
    only: Option<Vec<String>>,
    compiler: Option<PathBuf>,
    project: Option<String>,
    server: Option<String>,
    sessions: usize,
    custom_paths: Vec<PathBuf>,
}

/// Reads the options that say how the rules for Testing Library work.
fn testing_library_option(arguments: &mut Args, option: &str) -> bool {
    match option {
        "--testing-library-utils-module" => {
            let module = arguments.value(option);
            testing_library::set_utils_module(Some(module).filter(|module| !module.is_empty()));
        }
        "--testing-library-scope" => testing_library::set_scope_from_imports(),
        "--end-to-end-root" => testing_library::scope::set_end_to_end_root(arguments.value(option)),
        "--testing-library-upstream" => testing_library::set_upstream_only(),
        _ => return false,
    }
    true
}

impl Asked {
    fn read(rest: &[String]) -> Asked {
        let mut arguments = Args::new("typescript-lint", rest);
        let (mut list, mut out, mut only) = (None, None, None::<Vec<String>>);
        let (mut compiler, mut project, mut server, mut sessions) = (None, None, None, 1);
        let mut custom_paths = Vec::new();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--files" => list = Some(arguments.value("--files")),
                "--compiler" => compiler = Some(PathBuf::from(arguments.value("--compiler"))),
                "--project" => project = Some(arguments.value("--project")),
                "--server" => server = Some(arguments.value("--server")),
                "--typed-sessions" => {
                    sessions = typescript::rules::typed::sessions::count(&arguments.value("--typed-sessions"))
                        .unwrap_or_else(|problem| args::fail(&format!("typescript-lint: {problem}")));
                }
                "--out" => out = Some(arguments.value("--out")),
                "--rules" => {
                    let names = arguments.value("--rules");
                    let names = names.split(',').filter(|name| !name.is_empty());
                    only.get_or_insert_with(Vec::new).extend(names.map(String::from));
                }
                "--custom-rules" => custom_paths.push(PathBuf::from(arguments.value("--custom-rules"))),
                other if testing_library_option(&mut arguments, other) => {}
                other => arguments.unknown(other),
            }
        }
        Asked {
            list: arguments.required(list, "--files"),
            out,
            only,
            compiler,
            project,
            server,
            sessions,
            custom_paths,
        }
    }

    fn files(&self) -> Vec<typescript::rules::Listed> {
        let listed = |line: String| {
            let mut columns = line.split('\t').map(String::from);
            let path = columns.next().unwrap_or_default();
            let display = columns.next().unwrap_or_else(|| path.clone());
            typescript::rules::Listed {
                path,
                display,
                settings: columns.collect(),
            }
        };
        args::lines(&self.list).into_iter().map(listed).collect()
    }

    /// Stops when `--rules` names no rule or one nobody knows.
    fn check_rules(&self) {
        if self.only.as_ref().is_some_and(Vec::is_empty) {
            args::fail("typescript-lint: --rules names no rule");
        }
        let unknown = self.only.as_deref().map_or_default(typescript::rules::unknown);
        if !unknown.is_empty() {
            args::fail(&format!("unknown rules: {}", unknown.join(", ")));
        }
    }

    fn custom(&self) -> bool {
        let named = || self.only.iter().flatten().any(|name| name.starts_with("custom/"));
        !self.custom_paths.is_empty() || named()
    }
}

/// `typescript-lint --files <list> [--rules <a,b>] [--out <file>] [--testing-library-utils-module <suffix>]
/// [--compiler <tsc of TypeScript 7> --project <tsconfig.json> [--server <address>] [--typed-sessions <n>]]`: each line
/// of the list is the path to read, the path to report and `key=value` settings for that file, tabs between them; a
/// setting `<rule>.<fact>=<answer>` is a fact the caller worked out for that rule and file from its options. The
/// module suffix is `test-utils` unless given, and empty for none; `testing-library/utils-module=<suffix>` sets it for
/// one file and `testing-library/scope=off` leaves the file to no testing-library rule.
/// `testing-library/fallback-utils-module=<suffix>` is the module for a file under `--testing-library-scope` that
/// reaches no helper through its imports (empty for none); the scope check stays on.
/// A finding that holds only if the caller agrees has the `[kind, value]` questions to ask in `data.conditions`.
/// `--testing-library-scope` has the engine decide both for every file without such settings, by following the file's
/// imports as the preset does; `--end-to-end-root <folder>` names the folder of browser tests for that decision.
/// Rules that ask about types get them with `--compiler` and `--project`, on the files of that program; every other
/// file is handed back with `no-types`, and so is every file when the compiler's types are not available. There the rules that
/// can answer from names, imports and syntax do so. With `--server`,
/// the run's shared compiler server runs the rules that ask about types, when one listens there and no custom rule
/// is given; otherwise up to `--typed-sessions` compilers of the call's own, 1 unless given, share the files out.
pub fn lint(rest: &[String]) {
    let format = report::Format::given();
    let asked = Asked::read(rest);
    let started = Instant::now();
    let files = asked.files();
    asked.check_rules();
    let custom = asked.custom();
    if custom {
        let rules = custom_rules(&asked.custom_paths, asked.only.as_deref(), |language| {
            language.is_script()
        });
        crate::custom::typescript::activate(rules);
    }
    let rules = typescript::rules::selected(asked.only.as_deref());
    let findings = match (&asked.compiler, &asked.project) {
        (Some(compiler), Some(project)) => {
            let server = asked.server.as_deref().filter(|_| !custom);
            typescript::rules::lint_files_typed_by(&files, &rules, true, |typed| {
                let server = (server, asked.sessions);
                typescript::rules::typed::served::findings(typed, &rules, (compiler, project), server)
            })
        }
        _ => typescript::rules::lint_files(&files, &rules, None),
    };
    let names = rules.names();
    let typed = names.iter().filter(|name| typescript::rules::typed::is_typed(name));
    let typed: Vec<String> = typed.map(ToString::to_string).collect();
    let written = typescript::rules::written(&findings, |findings| {
        serde_json::to_string(&lint_report(findings, (&typed, custom), format)).expect("json")
    });
    args::emit(asked.out.as_deref(), &written);
    crate::custom::typescript::write_stats();
    eprintln!(
        "{} files, {} rules, {} findings; {:.0} ms",
        files.len(),
        rules.len(),
        findings.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
}

/// The report of a lint run: a `!parse` row hands the file back, a `!types` row the rules that need types on it, a
/// `_HandBack` row the rules its message names.
fn lint_report(
    findings: &[typescript::rules::Reported],
    (typed, custom): (&[String], bool),
    format: report::Format,
) -> serde_json::Value {
    let mut hand_backs = report::HandBacks::default();
    let mut listed = Vec::new();
    for reported in findings {
        let found = &reported.finding;
        match found.rule.as_str() {
            "!parse" => hand_backs.add(
                &found.file,
                [report::EVERY_RULE.to_string()],
                Reason::Unparsed,
                Some(found.message.clone()),
            ),
            "_HandBack" => {
                let rules = found
                    .message
                    .split(',')
                    .filter(|rule| !rule.is_empty())
                    .map(String::from);
                hand_backs.add(&found.file, rules, Reason::NotAnswered, None);
            }
            "!types" if typed.is_empty() && !custom => {}
            "!types" => {
                let rules = if typed.is_empty() {
                    vec![report::EVERY_RULE.to_string()]
                } else {
                    typed.to_vec()
                };
                hand_backs.add(&found.file, rules, Reason::NoTypes, Some(found.message.clone()));
            }
            _ => {
                let mut data = serde_json::Map::new();
                if !reported.conditions.is_empty() {
                    data.insert(
                        "conditions".into(),
                        serde_json::json!(
                            reported
                                .conditions
                                .iter()
                                .map(|(kind, value)| [kind, value])
                                .collect::<Vec<_>>()
                        ),
                    );
                }
                let [fix, suggestions] = typescript::rules::support::fixes::cells(&reported.offered);
                if !fix.is_null() {
                    data.insert("fix".into(), fix);
                }
                if !suggestions.is_null() {
                    data.insert("suggestions".into(), suggestions);
                }
                listed.push(report::finding(
                    &found.file,
                    &found.rule,
                    (found.line, found.column),
                    reported.end,
                    &found.message,
                    data,
                ));
            }
        }
    }
    match format {
        report::Format::Sarif => report::sarif(&listed, hand_backs.list()),
        report::Format::Report => report::report("typescript-lint", listed, hand_backs.list(), serde_json::Map::new()),
    }
}
