//! typescript-eslint's rules that need types, as the engine runs them on the program of its own session.
mod lint_rows;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

const RULES: &str = concat!(
    r#"type-aware=[{"name":"no-floating-promises"},{"name":"await-thenable"},{"name":"no-unsafe-enum-comparison"},"#,
    r#"{"name":"restrict-template-expressions","options":{"allowAny":false}}]"#
);

fn installed(package: &str, name: &str) -> Option<PathBuf> {
    let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../node_modules");
    Some(modules.join(package).join(name)).filter(|file| file.is_file())
}

/// The compiler that is linked into the engine, which answers in the engine's process, and one that is not.
fn compilers() -> Option<(PathBuf, PathBuf)> {
    if cfg!(not(all(target_os = "linux", target_arch = "x86_64"))) {
        return None;
    }
    installed("@tsrs/linux-x64-gnu", "tsrs").zip(installed("@typescript/typescript-linux-x64/lib", "tsc"))
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-type-aware")
}

fn linted(compiler: &Path, name: &str, settings: &str) -> Vec<Vec<Value>> {
    let scratch = std::env::temp_dir().join(format!("nitpicker-type-aware-{}-{}", std::process::id(), name.len()));
    std::fs::create_dir_all(&scratch).expect("folder");
    let (list, shared) = (scratch.join("files.tsv"), scratch.join("settings.txt"));
    std::fs::write(&list, format!("{}\t{name}\t#1\n", root().join(name).display())).expect("list");
    std::fs::write(&shared, format!("unread=1\n{settings}\n")).expect("settings");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", "_TypeAware", "--files"])
        .arg(&list)
        .arg("--settings")
        .arg(&shared)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(root().join("tsconfig.json"))
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    lint_rows::rows(&output.stdout)
}

fn places(rows: &[Vec<Value>]) -> Vec<Value> {
    let place = |row: &Vec<Value>| json!([row[1], row[2], row[3], row[5], row[6]]);
    rows.iter().map(place).collect()
}

#[test]
fn runs_the_rules_a_file_names_with_their_options() {
    let Some((linked, _)) = compilers() else {
        return;
    };
    assert_eq!(
        places(&linted(&linked, "src/promises.ts", RULES)),
        [
            json!(["@typescript-eslint/no-floating-promises", 2, 1, 2, 7]),
            json!(["@typescript-eslint/await-thenable", 4, 9, 4, 14]),
            json!(["@typescript-eslint/restrict-template-expressions", 16, 24, 16, 26]),
        ]
    );
    assert_eq!(
        places(&linted(&linked, "src/marked.ts", RULES)),
        [json!(["@typescript-eslint/no-floating-promises", 2, 1, 2, 7])]
    );
}

#[test]
fn hands_back_what_the_linter_would_answer_in_another_program() {
    let Some((linked, other)) = compilers() else {
        return;
    };
    let names = [
        "no-floating-promises",
        "await-thenable",
        "no-unsafe-enum-comparison",
        "restrict-template-expressions",
    ];
    let every = names.map(|name| format!("@typescript-eslint/{name}")).join(",");
    let handed =
        |rules: &str, name: &str| vec![vec![json!(name), json!("_HandBack"), json!(1), json!(1), json!(rules)]];
    assert_eq!(
        linted(&other, "src/promises.ts", RULES),
        handed(&every, "src/promises.ts")
    );
    let unknown = r#"type-aware=[{"name":"no-such-rule"}]"#;
    assert_eq!(
        linted(&linked, "src/marked.ts", unknown),
        handed("@typescript-eslint/no-such-rule", "src/marked.ts")
    );
    let unlisted = linted(&linked, "other/unlisted.ts", RULES);
    assert_eq!(unlisted[0][1], "!types");
}

#[test]
fn leaves_an_assertion_alone_after_a_guard_that_skips() {
    let Some((linked, _)) = compilers() else {
        return;
    };
    let rules = concat!(
        r#"type-aware=[{"name":"no-floating-promises"},{"name":"await-thenable"},"#,
        r#"{"name":"no-unnecessary-type-assertion"}]"#
    );
    let rows = linted(&linked, "src/guarded.ts", rules);
    let lines: Vec<&Value> = rows.iter().map(|row| &row[2]).collect();
    assert_eq!(lines, [&json!(12), &json!(20)]);
}
