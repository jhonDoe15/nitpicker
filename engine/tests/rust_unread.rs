use serde_json::Value;
use std::process::Command;

const LIB: &str = "pub fn save(name: &str, force: bool) {\n    if force {\n        wipe(name);\n    }\n}\n\
                   pub fn a() {\n    save(\"a\", true);\n}\n\
                   pub fn b() {\n    save(\"b\", false);\n}\n";
const OTHER: &str = "pub fn c(force: bool) {\n    let s = \"\n    save(\"c\", force);\n}\n";

fn flagged(files: &[(&str, &str)]) -> usize {
    let folder = std::env::temp_dir().join(format!("nitpicker-unread-{}-{}", std::process::id(), files.len()));
    std::fs::create_dir_all(&folder).expect("folder");
    for (name, text) in files {
        std::fs::write(folder.join(name), text).expect("source");
    }
    let out = folder.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["rust", "--rules", "no-boolean-flag-parameter", "--out"])
        .arg(&out)
        .arg(&folder)
        .status()
        .expect("engine");
    assert!(status.success());
    let report: Value = serde_json::from_slice(&std::fs::read(&out).expect("report")).expect("json");
    std::fs::remove_dir_all(&folder).expect("cleanup");
    report["findings"].as_array().expect("findings").len()
}

#[test]
fn a_rule_over_all_files_stays_quiet_while_one_is_unread() {
    assert_eq!(flagged(&[("lib.rs", LIB)]), 1);
    assert_eq!(flagged(&[("lib.rs", LIB), ("other.rs", OTHER)]), 0);
}
