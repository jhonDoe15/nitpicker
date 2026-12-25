//! DES_USAGE reads the string constants a method loads, not the operand stack, so it reports wrapped literals and
//! some static fields that CIPHER_INTEGRITY and ECB_MODE do not follow. The rows are what SpotBugs 4.9.8 with
//! FindSecBugs 1.14.0 reported for `tests/fixtures/spotbugs-des/c/D.java` (line numbers of its calls).
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

fn des_lines() -> BTreeSet<u64> {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-des");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-des-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&case)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "DES_USAGE")
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect()
}

#[test]
fn des_usage_follows_loaded_constants() {
    // a to g: wrapped literals and a local; h to k: static fields; q: KeyGenerator.
    let expected: BTreeSet<u64> = [12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 28].into_iter().collect();
    assert_eq!(des_lines(), expected);
}
