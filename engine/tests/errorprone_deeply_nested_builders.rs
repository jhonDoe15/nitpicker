//! DeeplyNested inside a chain of calls on a `Builder`: the rows and Error Prone's "Did you mean" sentence for its
//! fix are the ones Error Prone writes at several `MaxDepth` values. The engine leaves a file to Error Prone where its
//! fix throws (a chain through a variable or parentheses) or where it cannot print the builder's type.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

mod handed;

#[test]
fn deeply_nested_builder_chains_get_error_prones_fix() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let source = root.join("fixtures").join("errorprone-deep-builders");
    let listed =
        std::fs::read_to_string(root.join("expected").join("errorprone-deep-builders.json")).expect("expected");
    let cases: BTreeMap<String, serde_json::Value> = serde_json::from_str(&listed).expect("cases");
    for (depth, case) in cases {
        let out = std::env::temp_dir().join(format!(
            "nitpicker-engine-deep-builders-{depth}-{}.json",
            std::process::id()
        ));
        let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .arg(&source)
            .args(["--rules", "_ErrorProne", "--out"])
            .arg(&out)
            .arg("--errorprone-only")
            .arg("DeeplyNested")
            .arg("--deeply-nested-max-depth")
            .arg(&depth)
            .status()
            .expect("engine runs");
        assert!(status.success());
        let report: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
        let _ = std::fs::remove_file(&out);
        let prefix = format!("{}/", source.display());
        let findings = report["findings"].as_array().expect("findings");
        let handed: BTreeSet<String> = handed::handed_back(&report, &prefix)
            .into_iter()
            .map(|(file, _)| file)
            .collect();
        let wanted: BTreeSet<String> = serde_json::from_value(case["handed"].clone()).expect("handed");
        assert_eq!(handed, wanted, "files handed back at depth {depth}");
        let found: BTreeSet<(String, i64, i64, String)> = findings
            .iter()
            .filter(|finding| finding["rule"] == "DeeplyNested")
            .map(|finding| {
                let file = finding["file"].as_str().expect("file");
                let message = finding["message"].as_str().expect("message");
                let fix = message.split_once("\n  ").map_or("", |(_, fix)| fix).to_string();
                let place = (
                    finding["line"].as_i64().expect("line"),
                    finding["column"].as_i64().expect("column"),
                );
                (
                    file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                    place.0,
                    place.1,
                    fix,
                )
            })
            .collect();
        let rows: BTreeSet<(String, i64, i64, String)> = serde_json::from_value(case["rows"].clone()).expect("rows");
        let expected: BTreeSet<_> = rows.into_iter().filter(|(file, ..)| !handed.contains(file)).collect();
        assert_eq!(found, expected, "rows at depth {depth}");
    }
}
