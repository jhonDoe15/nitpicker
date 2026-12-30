//! Runs the rules that need the shared effects analysis on fixture projects with fake IO packages in each subproject's
//! `node_modules` (copied for the run from the effects fixture's `libraries`, then the fixture's own, then the
//! subproject's `installed`, since `node_modules` is never committed), and compares with what the ESLint version of
//! the rules reported for the same files with the JavaScript compiler.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const REMOTE_CALLS: [&str; 2] = ["no-remote-call-in-transaction", "no-remote-call-under-lock"];
const WRITES: [&str; 4] = [
    "no-retry-without-idempotency",
    "no-dual-write",
    "no-stale-retry-after-conflict",
    "no-unisolated-job-loop",
];
const LOOPS: [&str; 2] = ["no-lazy-relation-in-loop", "no-io-in-loop"];
const ROWS: [&str; 2] = ["no-whole-rows-for-one-value", "no-loaded-rows-saved-back"];
/// Exchanges for the fixture project: 566 with one question per alias and per file, 505 batched.
const LIMIT: u64 = 540;
const LOOKUPS: [&str; 1] = ["no-lookup-per-element"];
const JOINS: [&str; 1] = ["no-multiple-collection-joins"];
const KEYS: [&str; 1] = ["no-ambiguous-lookup-key"];
const WIDENING: [&str; 1] = ["no-known-value-widening"];
const RESOLVERS: [&str; 1] = ["no-query-per-parent"];
const LOCATOR: [&str; 1] = ["no-service-locator"];
const PRESENCE: [&str; 1] = ["no-presence-truthiness"];
const CYCLIC: [&str; 1] = ["no-unguarded-cyclic-recursion"];
const DECIDED: [&str; 1] = ["no-decided-condition"];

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

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("folder");
    for entry in std::fs::read_dir(from).expect("read folder").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn project(name: &str, tag: &str) -> (PathBuf, Vec<String>) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let fixture = fixtures.join(name);
    let root = std::env::temp_dir().join(format!("nitpicker-engine-{name}-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_tree(&fixture.join("project"), &root);
    let root = if cfg!(windows) {
        root
    } else {
        root.canonicalize().expect("root")
    };
    let mut subprojects: Vec<String> = std::fs::read_dir(&root)
        .expect("read folder")
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    subprojects.sort();
    let mut files = Vec::new();
    for subproject in subprojects {
        copy_tree(
            &fixtures.join("typescript-typed-effects/libraries"),
            &root.join(&subproject).join("node_modules"),
        );
        if fixture.join("libraries").is_dir() {
            copy_tree(&fixture.join("libraries"), &root.join(&subproject).join("node_modules"));
        }
        let own = root.join(&subproject).join("installed");
        if own.is_dir() {
            copy_tree(&own, &root.join(&subproject).join("node_modules"));
        }
        for entry in std::fs::read_dir(root.join(&subproject).join("src"))
            .expect("read folder")
            .flatten()
        {
            files.push(format!("{subproject}/src/{}", entry.file_name().to_string_lossy()));
        }
    }
    files.sort();
    (root, files)
}

/// The description of the project that nitpicker hands to a lint, which tells which files are test sources.
fn test_sources(root: &Path, files: &[String]) -> PathBuf {
    let listing = root.join("listing.txt");
    let listed: Vec<String> = files.iter().map(|file| posix(&root.join(file))).collect();
    std::fs::write(&listing, listed.join("\n")).expect("listing");
    let limits = serde_json::json!({"test": 1, "hook": 1});
    let project = serde_json::json!({
        "root": root,
        "listing": listing,
        "setupFiles": [],
        "timeouts": {"tiers": {"unit": limits, "integration": limits}, "parts": []},
        "libraries": {"validation": [], "logger": []},
    });
    let path = root.join("project.json");
    std::fs::write(&path, project.to_string()).expect("test sources");
    path
}

/// The settings of every rule, then the facts the plugin gives for files of the subproject, one per line of its
/// `engine-settings` file.
fn subproject_settings(root: &Path, file: &str, settings: &[String]) -> Vec<String> {
    let subproject = file.split('/').next().unwrap_or_default();
    let own = std::fs::read_to_string(root.join(subproject).join("engine-settings")).unwrap_or_default();
    settings
        .iter()
        .cloned()
        .chain(own.lines().map(str::to_string))
        .collect()
}

/// Lints the fixture's cases; the first `bare` of them are listed without the test sources, as files of a group
/// that does not turn the rules on are.
fn lint(rules: &[&str], root: &Path, files: &[String], (compiler, bare): (&Path, usize)) -> Vec<Row> {
    let list = root.join("list.tsv");
    let out = root.join("rows.json");
    let sources = test_sources(root, files);
    let settings: Vec<String> = rules
        .iter()
        .map(|rule| format!("{rule}.test-sources={}", sources.display()))
        .collect();
    let linted = files.iter().filter(|file| file.contains("/case-")).enumerate();
    let lines: Vec<String> = linted
        .map(|(place, file)| {
            let given = if place < bare { &[][..] } else { &settings[..] };
            format!(
                "{}\t{file}\t{}",
                root.join(file).display(),
                subproject_settings(root, file, given).join("\t")
            )
        })
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &rules.join(","), "--files"])
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(root.join("tsconfig.json"))
        .current_dir(root)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let mut rows: Vec<Row> = lint_rows::rows(std::fs::read_to_string(&out).expect("rows"));
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn compare(name: &str, rules: &[&str]) {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; {name} not compared");
        return;
    };
    let expected = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/expected/{name}.json"));
    let mut expected: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(expected).expect("expected")).expect("json");
    expected.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    let (root, files) = project(name, "compiler");
    let rows = lint(rules, &root, &files, (&compiler, 0));
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(rows, expected);
}

#[test]
fn remote_call_rules_match_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-effects", &REMOTE_CALLS);
}

#[test]
fn write_rules_match_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-writes", &WRITES);
}

#[test]
fn loop_rules_match_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-loops", &LOOPS);
}

#[test]
fn fan_out_rule_follows_a_helper_into_another_file() {
    compare("typescript-typed-fan-out", &["unbounded-fan-out"]);
}

#[test]
fn batch_suggestions_match_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-batches", &["no-io-in-loop"]);
}

#[test]
fn query_row_rules_match_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-rows", &ROWS);
}

#[test]
fn lookup_rules_match_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-lookups", &LOOKUPS);
}

#[test]
fn collection_join_rule_matches_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-joins", &JOINS);
}

#[test]
fn lookup_key_rule_matches_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-lookup-keys", &KEYS);
}

#[test]
fn known_value_widening_rule_matches_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-widening", &WIDENING);
}

#[test]
fn resolver_rule_matches_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-resolvers", &RESOLVERS);
}

#[test]
fn service_locator_rule_matches_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-locator", &LOCATOR);
}

#[test]
fn presence_truthiness_rule_matches_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-presence", &PRESENCE);
}

#[test]
fn cyclic_recursion_rule_matches_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-cyclic-recursion", &CYCLIC);
}

/// The first cases are listed without the test sources, the last of them a call of an interface member that
/// builds the implementation index; the cases after them still read the listing, so none is handed back and
/// their findings are the plugin's.
#[test]
fn files_after_some_without_test_sources_still_read_them() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; test sources not checked");
        return;
    };
    let expected = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/typescript-typed-effects.json");
    let expected: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(expected).expect("expected")).expect("json");
    let (root, files) = project("typescript-typed-effects", "bare");
    let cases: Vec<&String> = files.iter().filter(|file| file.contains("/case-")).collect();
    let bare = cases
        .iter()
        .position(|file| file.ends_with("p02/src/case-0060.ts"))
        .expect("case")
        + 1;
    let later: Vec<&str> = cases[bare..].iter().map(|file| file.as_str()).collect();
    let rows = lint(&REMOTE_CALLS, &root, &files, (&compiler, bare));
    let _ = std::fs::remove_dir_all(&root);
    let after = |rows: &[Row]| -> Vec<String> {
        let mut kept: Vec<String> = rows
            .iter()
            .filter(|row| later.iter().any(|file| row[0] == *file))
            .map(|row| serde_json::to_string(row).expect("text"))
            .collect();
        kept.sort();
        kept
    };
    assert!(!after(&expected).is_empty());
    assert_eq!(after(&rows), after(&expected));
}

#[test]
fn decided_condition_rule_matches_the_plugin_on_the_fixture_project() {
    compare("typescript-typed-decided", &DECIDED);
}

#[test]
fn every_file_says_that_it_has_no_types_without_the_compiler() {
    let (root, files) = project("typescript-typed-effects", "missing");
    let missing = std::env::temp_dir().join("nitpicker-engine-no-such-compiler");
    let rows = lint(&REMOTE_CALLS, &root, &files, (&missing, 0));
    let _ = std::fs::remove_dir_all(&root);
    let without_types = rows.iter().filter(|row| row[1] == "!types").count();
    assert_eq!(
        without_types,
        files.iter().filter(|file| file.contains("/case-")).count()
    );
}

/// Questions about aliases and file origins are asked in batches, so the number of exchanges with the compiler
/// stays far below one per heritage clause or program file.
#[test]
fn the_implementation_index_asks_alias_and_origin_questions_in_batches() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; round trips not counted");
        return;
    };
    let (root, files) = project("typescript-typed-effects", "trips");
    let list = root.join("list.tsv");
    let sources = test_sources(root.as_path(), &files);
    let settings = format!("no-remote-call-in-transaction.test-sources={}", sources.display());
    let linted: Vec<String> = files
        .iter()
        .filter(|file| file.contains("/case-"))
        .map(|file| format!("{}\t{file}\t{settings}", root.join(file).display()))
        .collect();
    std::fs::write(&list, linted.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", "no-remote-call-in-transaction", "--files"])
        .arg(&list)
        .arg("--out")
        .arg(root.join("rows.json"))
        .arg("--compiler")
        .arg(&compiler)
        .arg("--project")
        .arg(root.join("tsconfig.json"))
        .args(["--debug", "trace"])
        .current_dir(&root)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&root);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    let trips: u64 = text
        .lines()
        .find_map(|line| line.strip_prefix("compiler round trips: "))
        .expect("trace line")
        .trim()
        .parse()
        .expect("number");
    eprintln!("round trips: {trips}");
    assert!(trips < LIMIT, "{trips} round trips");
}
