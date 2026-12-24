//! What counts as having a limit or an order: collections, pages of rows and lists in a query.
use std::path::Path;
use std::process::Command;

fn locations(rule: &str, fixture: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-limits-{fixture}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(root.join("fixtures/own-rule-fp").join(fixture))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(root.join("rules/all.json"))
        .args(["--xpath-only", rule])
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut found: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let name = Path::new(finding["file"].as_str().expect("file")).file_name().expect("name").to_string_lossy();
            format!("{name}:{}", finding["line"].as_u64().expect("line"))
        })
        .collect();
    found.sort_unstable();
    found
}

/// An entry that `compute` or `computeIfPresent` can drop, and a key that only code can add, don't grow. A static
/// field lives as long as the process whatever its class is, and a cache built without a limit is a plain map.
#[test]
fn a_collection_grows_when_input_adds_keys_and_nothing_drops_them() {
    let expected = [
        "Caches.java:10",
        "Caches.java:11",
        "Rooms.java:15",
        "Rooms.java:16",
        "Shared.java:10",
        "Shared.java:11",
        "Shared.java:12",
    ];
    assert_eq!(locations("UnboundedCollectionField", "growing"), expected);
}

/// A page of a repository method needs an order in the method name, its query or the request, unless it is always the
/// first page. MongoDB queries, MyBatis placeholders and a query text built from literals are read too.
#[test]
fn a_page_of_rows_needs_an_order_wherever_it_is_asked_for() {
    let expected = [
        "BuiltPages.java:12",
        "BuiltPages.java:26",
        "BuiltPages.java:45",
        "OrderPages.java:27",
        "OrderPages.java:31",
        "OrderPages.java:35",
        "OrderPages.java:40",
    ];
    assert_eq!(locations("UnorderedQuery", "row-pages"), expected);
}

/// `@Size(max = ...)`, a page of a repository and a private method that only gets parts give the list a limit.
/// Criteria conditions, named parameters in a map and repeated placeholders bind one value per element as well.
#[test]
fn a_list_in_a_query_is_limited_where_it_comes_from() {
    let expected = ["Lookups.java:79", "Lookups.java:84", "Lookups.java:88", "Lookups.java:92", "Lookups.java:96"];
    assert_eq!(locations("UnboundedQueryArray", "list-sources"), expected);
}
