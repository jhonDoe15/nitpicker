//! SpotBugs names two places by what the code holds, not by how it is written: DMI_RANDOM_USED_ONLY_ONCE by the
//! type a local holds, and NP_NULL_ON_SOME_PATH by the local that is null on one path (#2776).
use std::process::Command;

#[test]
fn places_follow_the_stored_type_and_the_null_local() {
    let case = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs/places_followups");
    let out = std::env::temp_dir().join(format!("nitpicker-places-followups-{}.json", std::process::id()));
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
    let mut found: Vec<(String, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|f| {
            (
                f["rule"].as_str().unwrap().to_string(),
                f["data"]["symbol"]
                    .as_str()
                    .unwrap_or_default()
                    .split('|')
                    .next()
                    .unwrap()
                    .to_string(),
            )
        })
        .collect();
    found.sort();
    let expected = vec![
        (
            "DMI_RANDOM_USED_ONLY_ONCE".to_string(),
            "function:java.security.SecureRandom.nextBytes(byte[])".to_string(),
        ),
        (
            "NP_NULL_ON_SOME_PATH".to_string(),
            "variable:p.K.someNull(boolean)#g".to_string(),
        ),
        (
            "THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION".to_string(),
            "function:p.K.someNull(boolean)".to_string(),
        ),
    ];
    assert_eq!(found, expected);
}
