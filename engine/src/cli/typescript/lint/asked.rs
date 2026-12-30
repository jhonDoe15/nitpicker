//! What a `typescript-lint` call is asked to do, from its arguments and from what the caller writes to stdin.
use crate::cli::args::{self, Args};
use crate::typescript;
use crate::typescript::rules::typed::type_check::TypeCheck;
use crate::typescript::rules::{Setting, testing_library};
use std::path::PathBuf;

/// Says that the caller writes the rest of the arguments to stdin, one on each line, once it knows them.
pub const REST_ON_STDIN: &str = "--rest-on-stdin";
/// The line after the arguments on stdin of a caller that asks about the findings once they are written.
const TOLD: &str = "--told";
/// The arguments after this one are those of a second lint, which the call answers on the same parse.
const BESIDE: &str = "--beside";

/// The arguments of a call.
pub struct Asked {
    pub list: Option<String>,
    pub settings: Option<String>,
    pub out: Option<String>,
    pub only: Option<Vec<String>>,
    pub compiler: Option<PathBuf>,
    pub project: Option<String>,
    pub server: Option<String>,
    pub sessions: usize,
    pub type_check: Option<TypeCheck>,
    pub custom_paths: Vec<PathBuf>,
    /// Whether the caller keeps stdin open for questions about the findings.
    pub has_questions: bool,
    /// The second lint that the caller asks for beside this one.
    pub beside: Option<Box<Asked>>,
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

/// The setting a `#<number>` column stands for: that line of the `--settings` file, counted from 0.
fn shared_setting(shared: &[Setting], number: &str) -> Setting {
    let named = number.parse().ok().and_then(|index: usize| shared.get(index));
    let missing = || args::fail(&format!("typescript-lint: --settings has no line {number}"));
    named.cloned().unwrap_or_else(missing)
}

/// What the caller writes to stdin, a line at a time.
pub fn stdin_lines() -> impl Iterator<Item = String> {
    let failed = |problem| args::fail(&format!("typescript-lint: cannot read stdin: {problem}"));
    std::io::stdin().lines().map(move |line| line.unwrap_or_else(failed))
}

impl Asked {
    /// The arguments of a call, with those of the lint beside it.
    pub fn read(rest: &[String]) -> Asked {
        let Some(at) = rest.iter().position(|argument| argument == BESIDE) else {
            return Asked::one(rest);
        };
        let beside = Asked::one(&rest[at + 1..]);
        if beside.compiler.is_some() || beside.custom() {
            args::fail(&format!(
                "typescript-lint: the lint after {BESIDE} takes no compiler and no custom rules"
            ));
        }
        Asked {
            beside: Some(Box::new(beside)),
            ..Asked::one(&rest[..at])
        }
    }

    fn one(rest: &[String]) -> Asked {
        let mut arguments = Args::new("typescript-lint", rest);
        let (mut list, mut out, mut only) = (None, None, None::<Vec<String>>);
        let (mut compiler, mut project, mut server, mut sessions) = (None, None, None, 1);
        let (mut custom_paths, mut settings) = (Vec::new(), None);
        let (mut type_check, mut type_check_out) = (None, None);
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--files" => list = Some(arguments.value("--files")),
                "--settings" => settings = Some(arguments.value("--settings")),
                "--compiler" => compiler = Some(PathBuf::from(arguments.value("--compiler"))),
                "--project" => project = Some(arguments.value("--project")),
                "--server" => server = Some(arguments.value("--server")),
                "--typed-sessions" => {
                    sessions = typescript::rules::typed::sessions::count(&arguments.value("--typed-sessions"))
                        .unwrap_or_else(|problem| args::fail(&format!("typescript-lint: {problem}")));
                }
                "--type-check" => type_check = Some(arguments.value("--type-check")),
                "--type-check-out" => type_check_out = Some(arguments.value("--type-check-out")),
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
        let type_check = type_check.map(|job: String| {
            let out = arguments.required(type_check_out.take(), "--type-check-out");
            TypeCheck::read(&job, out).unwrap_or_else(|problem| args::fail(&format!("typescript-lint: {problem}")))
        });
        Asked {
            list,
            settings,
            out,
            only,
            compiler,
            project,
            server,
            sessions,
            type_check,
            custom_paths,
            has_questions: false,
            beside: None,
        }
    }

    /// The arguments the caller wrote to stdin; `None` when it closed it without any.
    pub fn told() -> Option<Asked> {
        let mut has_questions = false;
        let rest: Vec<String> = stdin_lines()
            .take_while(|line| {
                has_questions = line == TOLD;
                !has_questions
            })
            .collect();
        if rest.is_empty() {
            return None;
        }
        let asked = Asked {
            has_questions,
            ..Asked::read(&rest)
        };
        if asked.compiler.is_some() || asked.project.is_some() || asked.server.is_some() || asked.type_check.is_some() {
            args::fail(&format!(
                "typescript-lint: the flags of the compiler go before {REST_ON_STDIN}"
            ));
        }
        if asked.custom() {
            args::fail(&format!("typescript-lint: {REST_ON_STDIN} takes no custom rules"));
        }
        Some(asked)
    }

    pub fn files(&self) -> Vec<typescript::rules::Listed> {
        let lines = self.settings.as_deref().map_or_default(args::lines);
        let shared: Vec<Setting> = lines.into_iter().map(Setting::from).collect();
        let setting = |column: &str| match column.strip_prefix('#') {
            Some(number) => shared_setting(&shared, number),
            None => column.into(),
        };
        let listed = |line: String| {
            let mut columns = line.split('\t');
            let path = columns.next().unwrap_or_default().to_string();
            let display = columns.next().map_or_else(|| path.clone(), String::from);
            typescript::rules::Listed {
                path,
                display,
                settings: columns.map(setting).collect(),
            }
        };
        let missing = || args::fail("typescript-lint: --files is required");
        let list = self.list.as_deref().unwrap_or_else(missing);
        let mut files: Vec<_> = args::lines(list).into_iter().map(listed).collect();
        typescript::lint_facts::answer(&mut files)
            .unwrap_or_else(|problem| args::fail(&format!("typescript-lint: {problem}")));
        files
    }

    /// Stops when `--rules` names no rule or one nobody knows.
    pub fn check_rules(&self) {
        if self.only.as_ref().is_some_and(Vec::is_empty) {
            args::fail("typescript-lint: --rules names no rule");
        }
        let unknown = self.only.as_deref().map_or_default(typescript::rules::unknown);
        if !unknown.is_empty() {
            args::fail(&format!("unknown rules: {}", unknown.join(", ")));
        }
    }

    pub fn custom(&self) -> bool {
        let named = || self.only.iter().flatten().any(|name| name.starts_with("custom/"));
        !self.custom_paths.is_empty() || named()
    }
}
