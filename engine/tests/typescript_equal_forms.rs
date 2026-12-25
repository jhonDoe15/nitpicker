//! Runs the rules on the table of equal forms over a fixture project with the TypeScript compiler. A case is an
//! exported name of a fixture file or a method of its class: one that starts with `reports` must have exactly one
//! finding, one that starts with `silent` none.
mod lint_rows;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);
const RULES: &str = "no-full-list-for-early-answer,no-key-list-lookup";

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

fn case_name(line: &str) -> Option<&str> {
    let declared = ["export const ", "export function ", "  "]
        .iter()
        .find_map(|start| line.strip_prefix(start))?;
    let name = declared.split(|letter: char| !letter.is_ascii_alphanumeric()).next()?;
    (name.starts_with("reports") || name.starts_with("silent")).then_some(name)
}

/// The cases of a fixture file with the messages found in each.
fn findings_by_case(project: &str, file: &str, compiler: &Path) -> BTreeMap<String, Vec<String>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/equal-forms/project")
        .join(project);
    let source = folder.join("src").join(file);
    let scratch = std::env::temp_dir().join(format!(
        "nitpicker-engine-equal-forms-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&scratch).expect("folder");
    let (list, out) = (scratch.join("list.tsv"), scratch.join("out.json"));
    std::fs::write(&list, format!("{}\t{file}", source.display())).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(folder.join("tsconfig.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let rows: Vec<Vec<serde_json::Value>> = lint_rows::rows(std::fs::read_to_string(&out).expect("rows"));
    let _ = std::fs::remove_dir_all(&scratch);
    let text = std::fs::read_to_string(&source).expect("source");
    let starts: Vec<(u64, &str)> = (1..)
        .zip(text.lines())
        .filter_map(|(line, text)| case_name(text).map(|name| (line, name)))
        .collect();
    let mut cases: BTreeMap<String, Vec<String>> =
        starts.iter().map(|(_, name)| (name.to_string(), Vec::new())).collect();
    for row in rows {
        let line = row[2].as_u64().expect("line");
        let (_, case) = starts
            .iter()
            .rfind(|(start, _)| *start <= line)
            .expect("a finding belongs to a case");
        cases
            .get_mut(*case)
            .expect("case")
            .push(row[4].as_str().expect("message").to_string());
    }
    cases
}

fn check(project: &str, file: &str) {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; {file} not checked");
        return;
    };
    let cases = findings_by_case(project, file, &compiler);
    let wrong: Vec<_> = cases
        .iter()
        .filter(|(name, found)| found.len() != usize::from(name.starts_with("reports")))
        .collect();
    assert!(!cases.is_empty() && wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn chains_that_a_shorter_form_answers_are_reported() {
    check("", "case-chains.ts");
}

#[test]
fn callbacks_that_would_be_noticed_are_not_reported() {
    check("", "case-effects.ts");
}

#[test]
fn keys_listed_on_every_pass_are_reported() {
    check("", "case-keys.ts");
}

#[test]
fn a_larger_class_mixes_both() {
    check("", "case-mixed.ts");
}

#[test]
fn getters_and_missing_values_that_a_type_hides_are_seen() {
    check("", "case-hidden.ts");
}

#[test]
fn unusual_values_lists_and_objects_are_seen() {
    check("", "case-values.ts");
}

#[test]
fn missing_elements_and_holes_are_followed_to_where_they_come_from() {
    check("", "case-origins.ts");
}

#[test]
fn a_form_the_library_lacks_is_not_advised() {
    check("old", "case-library.ts");
}

#[test]
fn a_project_without_strict_null_checks_is_left_alone() {
    check("loose", "case-loose.ts");
}

#[test]
fn a_message_names_the_list_and_the_key() {
    let Some(compiler) = compiler() else { return };
    let cases = findings_by_case("", "case-keys.ts", &compiler);
    let listed = |part: &str| format!("Every key of `{part}` is listed on each pass to test for one.");
    let object = format!(
        "{} Ask the object: `Object.hasOwn(this.marks, name)`.",
        listed("this.marks")
    );
    let map = format!("{} Ask it directly: `byId.has(name)`.", listed("byId"));
    assert_eq!(cases["reportsKeysOfField"], [object]);
    assert_eq!(cases["reportsMapKeys"], [map]);
}

#[test]
fn a_part_with_an_operator_is_put_in_parentheses() {
    let Some(compiler) = compiler() else { return };
    let cases = findings_by_case("", "case-values.ts", &compiler);
    let advice = |case: &str| cases[case][0].rsplit_once(": ").expect("advice").1.to_string();
    assert_eq!(
        advice("reportsKeyOrOther"),
        "`some((item) => value(item) === (name ?? other))`."
    );
    assert!(cases["reportsChosenKey"][0].ends_with("`some((item) => value(item) === (isFirst ? 'a' : 'b'))`."));
    assert_eq!(advice("reportsEitherSet"), "`(some ?? all).has(name)`.");
}
