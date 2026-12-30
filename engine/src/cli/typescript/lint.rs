//! `typescript-lint`: runs the TypeScript rules on the listed files.
mod asked;

use super::super::java::custom_rules;
use crate::cli::args;
use crate::engine::report::{self, Reason};
use crate::typescript;
use crate::typescript::typed::report_types;
use crate::typescript::types::session::Session;
use asked::{Asked, REST_ON_STDIN, stdin_lines};
use std::sync::OnceLock;
use std::time::Instant;

/// `typescript-lint --files <list> [--settings <list>] [--rules <a,b>] [--out <file>]
/// [--testing-library-utils-module <suffix>] [--compiler <tsc of TypeScript 7> --project <tsconfig.json> [--server <address>] [--typed-sessions <n>] [--type-check <job> --type-check-out <file>]]`: each line
/// of the list is the path to read, the path to report and `key=value` settings for that file, tabs between them; a
/// setting `<rule>.<fact>=<answer>` is a fact the caller worked out for that rule and file from its options, and with
/// `project=<file>` the engine works out the facts of each `facts:<rule>=<options>` itself. A setting
/// many files share is written once, as a line of the `--settings` file, and `#<n>` stands for line n, from 0. The
/// setting `rules=<a,b>` names the rules of the call that are on for the file; without it all of them are. The
/// module suffix is `test-utils` unless given, and empty for none; `testing-library/utils-module=<suffix>` sets it for
/// one file and `testing-library/scope=off` leaves the file to no testing-library rule.
/// `testing-library/fallback-utils-module=<suffix>` is the module for a file under `--testing-library-scope` that
/// reaches no helper through its imports (empty for none); the scope check stays on.
/// A finding that holds only if the caller agrees has the `[kind, value]` questions to ask in `data.conditions`.
/// `--testing-library-scope` has the engine decide both for every file without such settings, by following the file's
/// imports as the preset does; `--end-to-end-root <folder>` names the folder of browser tests for that decision.
/// Rules that ask about types get them with `--compiler` and `--project`, on the files of that program; every other
/// file is handed back with `no-types`, and so is every file when the compiler's types are not available. There the
/// rules that can answer from names, imports and syntax do so. With `--server`, the run's shared compiler server runs
/// the rules that ask about types, when one listens there and no custom rule is given; otherwise up to
/// `--typed-sessions` compilers of the call's own, 1 unless given, share the files out.
/// `--type-check` names a file with a `typescript-typecheck` job of the typed server. The call's own compilers check
/// the project before they lint it, and the answer the server would give goes to `--type-check-out`.
/// With `--rest-on-stdin` as the last argument, the call's own compilers open the project, and check it, while the
/// caller still works out what to lint. It writes the other arguments, `--files`, `--rules` and `--out` among them, to
/// stdin, one on each line, and closes it. An empty stdin leaves nothing to lint. A caller that writes the line
/// `--told` after them may ask about the findings on the program that is open anyway: the call prints the line `written`
/// once they are in `--out`, and then answers each line of stdin, an input of the `report-types` check, with a line, which
/// is `null` when no compiler is left to ask.
/// After `--beside` come `--files`, `--settings`, `--rules` and `--out` of a second lint. Its answer is the one of a call
/// of its own without a compiler, but a file of both lints is read and parsed once.
pub fn lint(rest: &[String]) {
    match rest.split_last() {
        Some((last, start)) if last == REST_ON_STDIN => lint_when_told(start),
        _ => lint_listed(rest),
    }
}

fn lint_listed(rest: &[String]) {
    let asked = Asked::read(rest);
    let started = Instant::now();
    let mut work = Work::of(asked);
    let Work {
        asked,
        files,
        rules,
        custom,
    } = &mut work;
    let findings = match (&asked.compiler, &asked.project) {
        (Some(compiler), Some(project)) => {
            if *custom || asked.server.is_some() {
                let server = (asked.server.as_deref().filter(|_| !*custom), asked.sessions);
                typescript::rules::lint_files_typed_by(files, rules, true, |typed| {
                    typescript::rules::typed::served::findings(typed, rules, (compiler, project), server)
                })
            } else {
                let program = (compiler.as_path(), project.as_str());
                let type_check = asked.type_check.as_ref();
                typescript::rules::lint_files_in_sessions(files, rules, program, asked.sessions, type_check)
            }
        }
        _ => typescript::rules::lint_files(files, rules, None),
    };
    if let Some(type_check) = &asked.type_check {
        type_check.finish();
    }
    work.write(&findings, started);
}

fn lint_when_told(start: &[String]) {
    let start = Asked::read(start);
    let started = Instant::now();
    let (Some(compiler), Some(project), None) = (&start.compiler, &start.project, &start.server) else {
        let needs = "needs --compiler and --project, and takes no --server";
        args::fail(&format!("typescript-lint: {REST_ON_STDIN} {needs}"));
    };
    let told = OnceLock::new();
    let listed = OnceLock::new();
    let work = || {
        let work: &Work = told.get_or_init(|| Asked::told().map(Work::in_sessions)).as_ref()?;
        let files: &Vec<_> = listed.get_or_init(|| work.files.iter().collect());
        Some((files.as_slice(), &work.rules))
    };
    let program = (compiler.as_path(), project.as_str());
    let type_check = start.type_check.as_ref();
    let (findings, open) = typescript::rules::lint_in_waiting_sessions(work, program, start.sessions, type_check);
    if let Some(Some(work)) = told.get() {
        work.write(&findings, started);
        if work.asked.has_questions {
            println!("written");
            answer_questions(open);
        }
    }
}

fn answer_questions(mut open: Option<Session>) {
    for line in stdin_lines() {
        let questions: report_types::Input = serde_json::from_str(&line)
            .unwrap_or_else(|problem| args::fail(&format!("typescript-lint: cannot read the questions: {problem}")));
        let answers = open.as_mut().map(|session| report_types::check(session, &questions));
        println!("{}", answers.unwrap_or_default());
    }
}

/// What a call lints.
struct Work {
    asked: Asked,
    files: Vec<typescript::rules::Listed>,
    rules: typescript::rules::Selection,
    custom: bool,
}

impl Work {
    fn of(asked: Asked) -> Work {
        let files = asked.files();
        asked.check_rules();
        let custom = asked.custom();
        if custom {
            let rules = custom_rules(&asked.custom_paths, asked.only.as_deref(), |language| {
                language.is_script()
            });
            crate::custom::typescript::activate(rules);
        }
        if let Some(beside) = &asked.beside {
            beside.check_rules();
            typescript::rules::beside::ask(beside.files(), beside.only.as_deref().unwrap_or_default())
                .unwrap_or_else(|problem| args::fail(&format!("typescript-lint: the lint after --beside {problem}")));
        }
        let rules = typescript::rules::selected(asked.only.as_deref());
        Work {
            asked,
            files,
            rules,
            custom,
        }
    }

    fn in_sessions(asked: Asked) -> Work {
        let work = Work::of(asked);
        Work {
            rules: work.rules.in_sessions(),
            ..work
        }
    }

    fn write(&self, findings: &[typescript::rules::Reported], started: Instant) {
        let format = report::Format::given();
        let names = self.rules.names();
        let typed = names.iter().filter(|name| typescript::rules::typed::is_typed(name));
        let typed: Vec<String> = typed.map(ToString::to_string).collect();
        let written = typescript::rules::written(findings, |findings| {
            serde_json::to_string(&lint_report(findings, (&typed, self.custom), format)).expect("json")
        });
        args::emit(self.asked.out.as_deref(), &written);
        if let Some(beside) = &self.asked.beside {
            let written = typescript::rules::written(&typescript::rules::beside::answer(), |findings| {
                serde_json::to_string(&lint_report(findings, (&[], false), format)).expect("json")
            });
            args::emit(beside.out.as_deref(), &written);
        }
        crate::custom::typescript::write_stats();
        typescript::rules::rule_times::write();
        eprintln!(
            "{} files, {} rules, {} findings; {:.0} ms",
            self.files.len(),
            self.rules.len(),
            findings.len(),
            started.elapsed().as_secs_f64() * 1e3
        );
    }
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
                if let Some(range) = reported.silenced_over {
                    data.insert("silencedOver".into(), serde_json::json!(range));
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
