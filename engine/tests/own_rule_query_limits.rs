//! Where a list in a query gets its limit, and which pages of rows need an order.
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

/// `@Size(max = ...)`, a page of a repository and a private method that only gets parts give the list a limit.
/// Criteria conditions, named parameters in a map and repeated placeholders bind one value per element as well.
#[test]
fn a_list_in_a_query_is_limited_where_it_comes_from() {
    let expected = [
        "Edges.java:41",
        "Edges.java:59",
        "Edges.java:63",
        "Edges.java:69",
        "Edges.java:96",
        "Lookups.java:79",
        "Lookups.java:84",
        "Lookups.java:88",
        "Lookups.java:92",
        "Lookups.java:96",
    ];
    assert_eq!(locations("UnboundedQueryArray", "list-sources"), expected);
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
        "BuiltPages.java:69",
    ];
    assert_eq!(locations("UnorderedQuery", "row-pages"), expected);
}
