//! Which pages of rows need an order.
use std::path::Path;
use std::process::Command;

fn locations(rule: &str, fixture: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-query-{fixture}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root.join("fixtures/own-rule-fp").join(fixture))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(root.join("rules/all.json"))
        .args(["--xpath-only", rule])
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut found: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let name = Path::new(finding["file"].as_str().expect("file"))
                .file_name()
                .expect("name")
                .to_string_lossy();
            format!("{name}:{}", finding["line"].as_u64().expect("line"))
        })
        .collect();
    found.sort_unstable();
    found
}

/// MongoDB queries, MyBatis placeholders and a query text built from literals are read too.
#[test]
fn a_page_of_rows_needs_an_order_in_mongodb_mybatis_and_built_texts() {
    let expected = [
        "BuiltEdges.java:15",
        "BuiltEdges.java:21",
        "BuiltEdges.java:47",
        "BuiltEdges.java:54",
        "BuiltEdges.java:58",
        "BuiltPages.java:12",
        "BuiltPages.java:26",
        "BuiltPages.java:45",
    ];
    assert_eq!(locations("UnorderedQuery", "row-pages"), expected);
}
