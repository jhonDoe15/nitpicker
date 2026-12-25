//! The crypto patterns fold the strings SpotBugs' operand stack knows: `trim()`, `length()`, a bare
//! `new StringBuilder("X").toString()` and a `String` local built with `+=`. `strip()` and a builder with `append`
//! are not folded. A string stored in a `try` block, both branches of an `if`/`else`, a `do` body, a switch expression, a
//! `final` local read in a lambda and a constant `?:` fold too; a `catch` store or differing branches do not. Lines are those of the calls in `tests/fixtures/spotbugs-crypto-folds/c/F.java`.
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[test]
fn crypto_patterns_fold_known_strings() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-crypto-folds");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-crypto-folds-{}.json", std::process::id()));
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
    let rows: BTreeSet<(String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            matches!(
                finding["rule"].as_str(),
                Some("CIPHER_INTEGRITY" | "PADDING_ORACLE" | "WEAK_MESSAGE_DIGEST_MD5")
            )
        })
        .map(|finding| {
            (
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
            )
        })
        .collect();
    let mut expected: BTreeSet<(String, u64)> = [10, 12, 13, 14, 15, 16, 17, 21, 22, 23, 24, 25, 26, 27, 28]
        .into_iter()
        .map(|line| ("CIPHER_INTEGRITY".to_string(), line))
        .collect();
    expected.extend(
        [10, 12, 13, 16]
            .into_iter()
            .map(|line| ("PADDING_ORACLE".to_string(), line)),
    );
    expected.insert(("WEAK_MESSAGE_DIGEST_MD5".to_string(), 11));
    expected.insert(("WEAK_MESSAGE_DIGEST_MD5".to_string(), 20));
    assert_eq!(rows, expected);
}
