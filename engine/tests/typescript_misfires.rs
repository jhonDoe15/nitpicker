//! Cases of rules that reported correct code, against the findings of the ESLint rules
//! (`parity/typescript-lint-expected.mts` and `parity/typescript-typed-rule-expected.mts`, with
//! `NITPICKER_PARITY_FIXES=1`), and `no-copied-constant`, which only the engine runs.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const UNTYPED: [&str; 11] = [
    "affix.ts",
    "listings.ts",
    "parse.ts",
    "prefix.ts",
    "processes.ts",
    "realpath-bases.ts",
    "realpaths.ts",
    "recursion.ts",
    "report.ts",
    "spread.ts",
    "timeouts.test.ts",
];
const UNTYPED_RULES: &str = "no-unanchored-affix-replace,no-prefix-without-boundary,no-unguarded-json-parse,\
                             no-accumulating-group-spread,no-raised-test-timeout,\
                             require-promise-reject,no-filtered-positional-pairing,\
                             no-unescaped-html-interpolation,no-whole-list-json-text,no-truncating-pair-split,\
                             no-unguarded-recursion-entry,no-unsafe-path-join";
const TIMEOUT_SETTINGS: &str = "\tno-raised-test-timeout.test-ceiling=30000\tno-raised-test-timeout.hook-ceiling=10000";
const SHAPES: [&str; 8] = [
    "cleanup.ts",
    "guard-default.ts",
    "guard-local.ts",
    "guard-namespace.ts",
    "guard-other-module.ts",
    "html.ts",
    "preconditions.ts",
    "sockets.ts",
];
const SHAPE_RULES: &str = "no-unescaped-html-interpolation,no-cleanup-skipped-on-failure,\
                           no-mismatched-precondition-message,require-error-listener,report-module-load-effects";
const LOGGER_SETTINGS: &str = "\tno-dropped-log-arguments.loggers=[\"winston\"]";
const TYPED: [&str; 5] = [
    "branches.ts",
    "coercions.ts",
    "keys.ts",
    "replacements.ts",
    "widening.ts",
];
const TYPED_RULES: &str =
    "no-ambiguous-lookup-key,no-expanding-replacement-string,no-known-value-widening,no-decided-condition";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-misfires")
}

fn compiler() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("NITPICKER_TYPESCRIPT_COMPILER") {
        return Some(PathBuf::from(named));
    }
    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "x86_64") => "darwin-x64",
        ("macos", "aarch64") => "darwin-arm64",
        ("windows", "x86_64") => "win32-x64",
        ("windows", "aarch64") => "win32-arm64",
        _ => return None,
    };
    let name = if cfg!(windows) { "tsc.exe" } else { "tsc" };
    let installed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../node_modules/@typescript/typescript-{platform}/lib/{name}"));
    installed.is_file().then_some(installed)
}

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn lint(folder: &str, files: &[&str], rules: &str, compiler: Option<&Path>) -> Vec<Row> {
    let root = fixtures().join(folder);
    let scratch = |extension: &str| {
        std::env::temp_dir().join(format!(
            "nitpicker-misfires-{}-{}.{extension}",
            folder.replace('/', "-"),
            std::process::id()
        ))
    };
    let (list, out) = (scratch("tsv"), scratch("json"));
    let line = |file: &str| {
        let settings = match file {
            "timeouts.test.ts" => TIMEOUT_SETTINGS,
            "logs.ts" => LOGGER_SETTINGS,
            _ => "",
        };
        format!("{}\t{file}{settings}", root.join(file).display())
    };
    let lines: Vec<String> = files.iter().map(|file| line(file)).collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .args(["typescript-lint", "--rules", rules, "--files"])
        .arg(&list)
        .arg("--out")
        .arg(&out);
    if let Some(compiler) = compiler {
        command
            .arg("--compiler")
            .arg(compiler)
            .arg("--project")
            .arg(root.join("tsconfig.json"));
    }
    assert!(command.status().expect("engine runs").success());
    let rows = lint_rows::rows(std::fs::read_to_string(&out).expect("rows"));
    let _ = std::fs::remove_file(&list);
    let _ = std::fs::remove_file(&out);
    sorted(rows)
}

fn expected(name: &str) -> Vec<Row> {
    sorted(serde_json::from_str(&std::fs::read_to_string(fixtures().join(name)).expect("expected")).expect("json"))
}

#[test]
fn untyped_rules_stay_silent_on_the_misfire_cases() {
    assert_eq!(
        lint("untyped", &UNTYPED, UNTYPED_RULES, None),
        expected("untyped.expected.json")
    );
}

#[test]
fn typed_rules_stay_silent_on_the_misfire_cases() {
    if let Some(compiler) = compiler() {
        assert_eq!(
            lint("typed", &TYPED, TYPED_RULES, Some(&compiler)),
            expected("typed.expected.json")
        );
    }
}

#[test]
fn other_spellings_report_only_the_real_findings() {
    assert_eq!(
        lint("shapes", &SHAPES, SHAPE_RULES, None),
        expected("shapes.expected.json")
    );
}

#[test]
fn types_and_functions_of_other_files_settle_what_a_name_holds() {
    let rules = "no-partial-output-assertion,require-tree-sitter-error-check";
    let files = [
        "lists/membership.test.ts",
        "lists/imported.test.ts",
        "lists/held.test.ts",
        "lists/untyped.test.js",
        "trees/passed.ts",
        "trees/walks.ts",
    ];
    assert_eq!(
        lint("declared", &files, rules, None),
        expected("declared.expected.json")
    );
}

#[test]
fn a_git_call_is_judged_by_its_own_environment() {
    let files = ["calls.test.js", "process.test.js", "unrelated.test.js"];
    assert_eq!(
        lint("gitenv", &files, "no-inherited-git-environment", None),
        expected("gitenv.expected.json")
    );
}

#[test]
fn a_file_that_imports_a_broken_one_is_checked_with_the_import_unknown() {
    let found = lint(
        "declared/lists",
        &["broken.test.ts"],
        "no-partial-output-assertion",
        None,
    );
    let lines: Vec<_> = found
        .iter()
        .map(|row| (row[1].as_str().expect("rule"), row[2].as_u64()))
        .collect();
    let rule = "nitpicker/no-partial-output-assertion";
    assert_eq!(lines, [(rule, Some(5)), (rule, Some(6))]);
}

#[test]
fn a_quoted_format_key_names_the_format_of_a_winston_logger() {
    let found = lint("loggers", &["logs.ts"], "no-dropped-log-arguments", None);
    let mut lines: Vec<u64> = found.iter().map(|row| row[2].as_u64().expect("line")).collect();
    lines.sort_unstable();
    assert_eq!(lines, [11, 14]);
}

#[test]
fn a_word_under_an_unrelated_property_is_not_a_copied_constant() {
    let found = lint("copied", &["levels.test.ts"], "no-copied-constant", None);
    let mut lines: Vec<u64> = found.iter().map(|row| row[2].as_u64().expect("line")).collect();
    lines.sort_unstable();
    assert_eq!(lines, [4, 5, 6]);
}
