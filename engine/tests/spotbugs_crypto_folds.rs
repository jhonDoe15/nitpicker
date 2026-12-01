//! The crypto patterns fold the strings SpotBugs' operand stack knows: `trim()`, `length()`, a bare
//! `new StringBuilder("X").toString()` and a `String` local built with `+=`. `strip()` and a builder with `append`
//! are not folded. Lines are those of the calls in `tests/fixtures/spotbugs-crypto-folds/c/F.java`.
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[test]
fn crypto_patterns_fold_known_strings() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-crypto-folds");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-crypto-folds-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg(&case).args(["--rules", "_SpotBugs", "--out"]).arg(&out).status().expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let rows: BTreeSet<(String, u64)> = report["findings"].as_array().expect("findings").iter().map(|finding| (finding["rule"].as_str().expect("rule").to_string(), finding["line"].as_u64().expect("line"))).collect();
    let mut expected: BTreeSet<(String, u64)> = [9, 11, 12, 13, 14, 15, 16].into_iter().map(|line| ("CIPHER_INTEGRITY".to_string(), line)).collect();
    expected.extend([9, 11, 12, 15].into_iter().map(|line| ("PADDING_ORACLE".to_string(), line)));
    expected.insert(("WEAK_MESSAGE_DIGEST_MD5".to_string(), 10));
    assert_eq!(rows, expected);
}
