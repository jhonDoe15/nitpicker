use serde_json::Value;
use std::process::Command;

const LIB: &str = "pub fn save(name: &str, force: bool) {\n    if force {\n        wipe(name);\n    }\n}\n\
                   pub fn a() {\n    save(\"a\", true);\n}\n\
                   pub fn b() {\n    save(\"b\", false);\n}\n";
const OTHER: &str = "pub fn c(force: bool) {\n    let s = \"\n    save(\"c\", force);\n}\n";

const MARKED: &str = "pub fn w(out: &mut String) {\n    write!(out, \"x\").expect(\"write\");\n}\n\
                      pub fn r() {\n    let re = regex::Regex::new(\"a+\").expect(\"regex\");\n}\n";
const CRATE: (&str, &str) = ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n");
const DROPS: &str = "pub fn save() -> Result<(), String> {\n    Err(String::new())\n}\n\
                     pub fn d(path: &str) {\n    std::fs::write(path, \"x\").ok();\n    let _ = save();\n}\n";

fn found(rule: &str, files: &[(&str, &str)]) -> Vec<(String, u64)> {
    let folder = std::env::temp_dir().join(format!(
        "nitpicker-unread-{}-{rule}-{}",
        std::process::id(),
        files.len()
    ));
    std::fs::create_dir_all(&folder).expect("folder");
    for (name, text) in files {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folders");
        std::fs::write(path, text).expect("source");
    }
    let out = folder.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["rust", "--rules", rule, "--out"])
        .arg(&out)
        .arg(&folder)
        .status()
        .expect("engine");
    assert!(status.success());
    let report: Value = serde_json::from_slice(&std::fs::read(&out).expect("report")).expect("json");
    std::fs::remove_dir_all(&folder).expect("cleanup");
    let rows = report["findings"].as_array().expect("findings");
    rows.iter()
        .map(|row| {
            (
                row["rule"].as_str().expect("rule").to_string(),
                row["line"].as_u64().expect("line"),
            )
        })
        .collect()
}

#[test]
fn a_rule_over_all_files_stays_quiet_while_one_is_unread() {
    let rule = "no-boolean-flag-parameter";
    assert_eq!(found(rule, &[("lib.rs", LIB)]).len(), 1);
    assert_eq!(found(rule, &[("lib.rs", LIB), ("other.rs", OTHER)]), []);
}

#[test]
fn marks_that_hide_another_tools_finding_stay_while_a_file_is_unread() {
    let marks = found("_CertainResult", &[("lib.rs", MARKED)]);
    assert!(!marks.is_empty());
    assert_eq!(
        found("_CertainResult", &[("lib.rs", MARKED), ("other.rs", OTHER)]),
        marks
    );
}

#[test]
fn what_one_file_shows_stays_while_another_is_unread() {
    let rule = "no-silent-error-drop";
    let complete = found(rule, &[CRATE, ("src/lib.rs", DROPS)]);
    let partial = found(rule, &[CRATE, ("src/lib.rs", DROPS), ("src/other.rs", OTHER)]);
    let lines =
        |rows: &[(String, u64)]| -> Vec<u64> { rows.iter().filter(|row| row.0 == rule).map(|row| row.1).collect() };
    assert_eq!(lines(&complete), [5, 6]);
    assert_eq!(lines(&partial), [5]);
}
