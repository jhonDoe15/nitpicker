//! The Rust commands on `tests/fixtures/rust`: structure facts as `expected-structure.json` records them (checked
//! by hand), token and near duplicates, custom rules, and the folders a walk leaves out.
use serde_json::Value;
use std::process::{Command, Output};

fn engine(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("engine")
}

fn json(output: &Output) -> Value {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("json")
}

#[test]
fn structure_facts_match_the_hand_checked_fixture() {
    let found = json(&engine(&["rust-structure", "tests/fixtures/rust/structure"]));
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/rust/expected-structure.json"
        ))
        .expect("expected"),
    )
    .expect("json");
    assert_eq!(found, expected);
}

#[test]
fn token_duplicates_need_the_same_names_and_near_duplicates_do_not() {
    let report = json(&engine(&[
        "rust",
        "tests/fixtures/rust/duplicates",
        "--duplicates",
        "30",
    ]));
    let duplicates = report["duplicates"].as_array().expect("duplicates");
    assert_eq!(duplicates.len(), 1, "{duplicates:?}");
    assert_eq!(
        duplicates[0]["first"],
        serde_json::json!(["tests/fixtures/rust/duplicates/legacy.rs", 3])
    );
    assert_eq!(
        duplicates[0]["second"],
        serde_json::json!(["tests/fixtures/rust/duplicates/orders.rs", 7])
    );
    let reuse = engine(&["rust-reuse", "tests/fixtures/rust/duplicates"]);
    let units: Vec<Value> = String::from_utf8_lossy(&reuse.stdout)
        .lines()
        .flat_map(|line| {
            serde_json::from_str::<Value>(line).expect("line")["nearDuplicateUnits"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .collect();
    let ids: Vec<&str> = units
        .iter()
        .map(|unit| unit["id"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        ids,
        [
            "tests/fixtures/rust/duplicates/invoices.rs#open_amount",
            "tests/fixtures/rust/duplicates/legacy.rs#legacy_unpaid_total",
            "tests/fixtures/rust/duplicates/orders.rs#unpaid_total"
        ]
    );
    let input = std::env::temp_dir().join(format!("nitpicker-rust-near-{}.txt", std::process::id()));
    let output = input.with_extension("out");
    let header = serde_json::json!({ "lists": [[[0], [1], [2]]] });
    let lines: Vec<String> = std::iter::once(header.to_string())
        .chain(units.iter().map(|unit| unit["tree"].to_string()))
        .collect();
    std::fs::write(&input, lines.join("\n") + "\n").expect("write");
    let searched = engine(&[
        "near-duplicate-search",
        "--in",
        &input.display().to_string(),
        "--out",
        &output.display().to_string(),
    ]);
    assert_eq!(
        searched.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&searched.stderr)
    );
    let text = std::fs::read_to_string(&output).expect("output");
    let _ = (std::fs::remove_file(&input), std::fs::remove_file(&output));
    let list: Value = serde_json::from_str(text.lines().last().expect("list")).expect("json");
    assert_eq!(list["pairs"], serde_json::json!([[0, 1], [0, 2], [1, 2]]));
}

#[test]
fn custom_rules_report_where_their_patterns_match() {
    let report = json(&engine(&[
        "rust",
        "tests/fixtures/rust/rules/sample.rs",
        "--custom-rules",
        "tests/fixtures/rust/rules",
        "--custom-rules",
        "../docs/custom-rules/cookbook",
    ]));
    let rows: Vec<(String, u64, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|found| {
            (
                found["rule"].as_str().unwrap_or_default().to_string(),
                found["line"].as_u64().unwrap_or(0),
                found["column"].as_u64().unwrap_or(0),
            )
        })
        .collect();
    let expected = [
        ("custom/no-unwrap-outside-tests", 4, 17),
        ("custom/rust-push-str-format", 6, 5),
        ("custom/unwrap-in-macro-arguments", 15, 39),
    ];
    assert_eq!(
        rows,
        expected.map(|(rule, line, column)| (rule.to_string(), line, column))
    );
    let examples = engine(&["test-rules", "tests/fixtures/rust/rules"]);
    assert_eq!(String::from_utf8_lossy(&examples.stdout), "");
    assert_eq!(examples.status.code(), Some(0));
}

#[test]
fn only_known_rules_can_be_named() {
    let format = engine(&["rust", "tests/fixtures/rust/rules/sample.rs", "--format", "xml"]);
    assert_eq!(format.status.code(), Some(2));
    let output = engine(&["rust", "tests/fixtures/rust/rules/sample.rs", "--rules", "MagicNumber"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("unknown rules: MagicNumber (built-in: no-unchecked-byte-slice")
    );
}

#[test]
fn a_walk_leaves_out_build_output_and_hidden_folders() {
    let root = std::env::temp_dir().join(format!("nitpicker-rust-walk-{}", std::process::id()));
    for folder in ["src", "target/debug/build", ".git", "node_modules/x"] {
        std::fs::create_dir_all(root.join(folder)).expect("folder");
        std::fs::write(root.join(folder).join("a.rs"), "fn a() {}\n").expect("file");
    }
    std::fs::write(root.join("src").join("broken.rs"), "fn b( {\n").expect("file");
    let report = json(&engine(&["rust", &root.display().to_string()]));
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(report["files"], 2);
    let functions: Vec<&str> = report["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .map(|function| function["name"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(functions, ["a"]);
    let hand_backs = report["handBacks"].as_array().expect("hand-backs");
    assert_eq!(hand_backs.len(), 1, "{hand_backs:?}");
    assert!(
        hand_backs[0]["file"]
            .as_str()
            .unwrap_or_default()
            .ends_with("broken.rs")
    );
}

#[test]
fn a_module_declared_for_tests_in_another_file_is_test_code() {
    let root = std::env::temp_dir().join(format!("nitpicker-declared-tests-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).expect("folder");
    let work =
        "pub fn front(mut queue: Vec<u8>) {\n    while !queue.is_empty() {\n        queue.remove(0);\n    }\n}\n";
    std::fs::write(root.join("src/lib.rs"), "#[cfg(test)]\nmod fixtures;\nmod used;\n").expect("lib");
    std::fs::write(root.join("src/fixtures.rs"), work).expect("fixtures");
    std::fs::write(root.join("src/used.rs"), work).expect("used");
    let shown = root.display().to_string();
    let listed = json(&engine(&["rust-structure", &shown, "--test-files"]));
    let report = json(&engine(&["rust", &shown, "--rules", "no-vec-front-shift-in-loop"]));
    std::fs::remove_dir_all(&root).expect("cleanup");
    let ends = |value: &serde_json::Value, name: &str| value.as_str().is_some_and(|file| file.ends_with(name));
    let declared = listed["testFiles"].as_array().expect("testFiles");
    assert_eq!(declared.len(), 1);
    assert!(ends(&declared[0], "fixtures.rs"));
    let findings = report["findings"].as_array().expect("findings");
    assert_eq!(findings.len(), 1);
    assert!(findings[0].to_string().contains("used.rs"));
}
