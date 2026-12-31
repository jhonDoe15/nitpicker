use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const BODY: &str = "(p: string) => p.split('\\\\').join('/');\n";

fn copy(name: &str) -> String {
    format!("export const {name} = {BODY}")
}

fn reported(case: &str, files: &[(&str, String)]) -> Vec<String> {
    let project = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("copies-{case}"));
    let _ = std::fs::remove_dir_all(&project);
    for (path, text) in files.iter().chain(&[("package.json", "{\"name\":\"p\"}".to_string())]) {
        let file = project.join(path);
        std::fs::create_dir_all(file.parent().expect("folder")).expect("project folder");
        std::fs::write(file, text).expect("project file");
    }
    let listed: Vec<&str> = files.iter().map(|(path, _)| *path).collect();
    std::fs::write(project.join("list"), listed.join("\n")).expect("file list");
    let alone = found(&project, &["--rules", "helper-copy"]);
    assert_eq!(alone, found(&project, &[]), "the rule reports the same on its own");
    alone
}

fn found(project: &Path, rules: &[&str]) -> Vec<String> {
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["helpers", "--language", "typescript", "--findings", "--project"])
        .arg(project)
        .arg("--files")
        .arg(project.join("list"))
        .arg("--out")
        .arg(project.join("out.json"))
        .args(rules)
        .status()
        .expect("engine");
    assert!(status.success());
    let report = std::fs::read_to_string(project.join("out.json")).expect("report");
    let report: Value = serde_json::from_str(&report).expect("json");
    let found = report["findings"].as_array().expect("findings").iter();
    found
        .filter(|row| row["rule"] == "helper-copy")
        .map(|row| {
            format!(
                "{} {}",
                row["file"].as_str().unwrap_or_default(),
                row["message"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

fn told(file: &str, name: &str, target: &str, at: &str) -> String {
    format!("{file} `{name}` has the same body as `{target}` in {at}, which it can call.")
}

#[test]
fn a_group_is_one_finding_that_names_the_shared_copy() {
    let files = [
        ("src/a/one.ts", copy("slashed")),
        ("src/b/two.ts", copy("toPosix")),
        ("src/shared/paths.ts", copy("posix")),
        (
            "src/a/use.ts",
            "import { posix } from '../shared/paths';\nexport const at = posix;\n".to_string(),
        ),
        (
            "src/b/use.ts",
            "import { posix } from '../shared/paths';\nexport const at = posix;\n".to_string(),
        ),
    ];
    let expected = told("src/a/one.ts", "slashed", "posix", "src/shared/paths.ts");
    assert_eq!(
        reported("shared", &files),
        vec![format!("{expected} So can the same body at src/b/two.ts:1.")]
    );
}

#[test]
fn a_third_copy_that_is_written_otherwise_leaves_the_group_alone() {
    let bracketed = "export const other = (p: string) => (p.split('\\\\')).join('/');\n";
    let mut files = vec![
        ("src/a/one.ts", copy("slashed")),
        ("src/shared/paths.ts", copy("posix")),
    ];
    let used = "import { posix } from '../shared/paths';\nexport const at = posix;\n";
    files.push(("src/a/use.ts", used.to_string()));
    assert_eq!(reported("twins", &files).len(), 1);
    files.push(("src/shared/other.ts", bracketed.to_string()));
    assert_eq!(reported("inexact", &files), Vec::<String>::new());
}

#[test]
fn a_copy_in_a_folder_the_caller_does_not_depend_on_is_not_offered() {
    let files = [
        ("src/billing/one.ts", copy("slashed")),
        ("src/orders/two.ts", copy("posix")),
    ];
    assert_eq!(reported("apart", &files), Vec::<String>::new());
}

#[test]
fn a_copy_in_an_enclosing_folder_is_offered() {
    let files = [("src/posix.ts", copy("posix")), ("src/orders/two.ts", copy("slashed"))];
    assert_eq!(
        reported("outer", &files),
        vec![told("src/orders/two.ts", "slashed", "posix", "src/posix.ts")]
    );
}

#[test]
fn two_names_for_one_body_in_one_file_are_left_alone() {
    let files = [("src/a.ts", format!("{}{}", copy("readPath"), copy("writePath")))];
    assert_eq!(reported("aliases", &files), Vec::<String>::new());
}

#[test]
fn copies_a_call_would_not_fit_are_left_alone() {
    let typed = "type F = (p: string) => string;\nexport const fa: F = (p) => p.split('\\\\').join('/');\n";
    let guard = |name: &str| format!("export const {name} = (v: unknown): v is string => typeof v === 'object';\n");
    let entry = format!("{}process.exit(0);\n", copy("posix"));
    let hosted = format!("'use server';\n{}", copy("posix"));
    let cases: [(&str, [(&str, String); 2]); 6] = [
        (
            "contextual",
            [
                ("src/a.ts", typed.to_string()),
                ("src/x/b.ts", typed.replace("fa", "fb")),
            ],
        ),
        (
            "guard",
            [("src/a.ts", guard("isText")), ("src/x/b.ts", guard("isName"))],
        ),
        ("runs", [("src/main.ts", entry), ("src/x/b.ts", copy("slashed"))]),
        ("server", [("src/a.ts", hosted), ("src/x/b.ts", copy("slashed"))]),
        (
            "fixture",
            [
                ("src/posix.ts", copy("posix")),
                ("src/__fixtures__/b.ts", copy("slashed")),
            ],
        ),
        (
            "script",
            [
                ("src/posix.ts", copy("posix")),
                ("src/x/b.js", copy("slashed").replace(": string", "")),
            ],
        ),
    ];
    for (name, files) in cases {
        assert_eq!(reported(name, &files), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn tests_small_bodies_and_unchecked_guards_are_left_alone() {
    let guard = |name: &str| {
        format!("export type Id = string;\nexport const {name} = (v: unknown): v is Date => typeof v === 'object';\n")
    };
    let cases: [(&str, [(&str, String); 2]); 3] = [
        (
            "test",
            [("src/posix.ts", copy("posix")), ("src/x.test.ts", copy("slashed"))],
        ),
        (
            "small",
            [
                (
                    "src/a.ts",
                    "export const millis = (s: number) => s * 1000;\n".to_string(),
                ),
                (
                    "src/b.ts",
                    "export const grams = (kg: number) => kg * 1000;\n".to_string(),
                ),
            ],
        ),
        (
            "unchecked-guard",
            [("src/a.ts", guard("isDate")), ("src/b.ts", guard("isDay"))],
        ),
    ];
    for (name, files) in cases {
        assert_eq!(reported(name, &files), Vec::<String>::new(), "{name}");
    }
}
