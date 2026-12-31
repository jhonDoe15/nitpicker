//! The rules over small projects.
use super::{Request, Source, answer};
use crate::project::exceptions::Exceptions;
use serde_json::json;

fn sources(files: &[(&str, &str)]) -> Vec<Source> {
    let source = |(file, text): &(&str, &str)| Source {
        path: String::new(),
        display: (*file).to_string(),
        module: String::new(),
        text: (*text).to_string(),
    };
    files.iter().map(source).collect()
}

fn found(files: &[(&str, &str)], request: &serde_json::Value) -> Vec<String> {
    let request: Request = serde_json::from_value(request.clone()).expect("a request");
    let answer = answer(&sources(files), &request, &Exceptions::default());
    let row = |row: &crate::project::rows::Row| format!("{} {} {}", row.rule, row.path, row.identity);
    answer.findings.iter().map(row).collect()
}

const CLEAN: &str =
    "private static String clean(String v) { return v.trim().toLowerCase(); } String f() { return clean(x); }";

#[test]
fn a_copied_helper_and_a_name_of_two_types_are_found() {
    let first = format!("package a;\nclass First {{ {CLEAN} }}");
    let second = format!("package b;\nclass Second {{ {CLEAN} }}");
    let files = [
        ("a/First.java", first.as_str()),
        ("b/Second.java", second.as_str()),
        ("c/Item.java", "package c;\npublic class Item { int a; }"),
        ("d/Item.java", "package d;\npublic class Item { long b; }"),
        (
            "e/Both.java",
            "package e;\nimport c.Item;\nclass Both { Item a; d.Item b; }",
        ),
    ];
    assert_eq!(
        found(&files, &json!({ "packages": [{ "root": "" }] })),
        [
            "duplicate-definition a/First.java duplicate:First.clean",
            "duplicate-definition b/Second.java duplicate:Second.clean",
            "exported-name-collision c/Item.java collision:Item",
            "exported-name-collision d/Item.java collision:Item",
        ]
    );
}

#[test]
fn an_edit_to_one_of_two_copies_is_found_against_the_earlier_files() {
    let folder = std::env::temp_dir().join(format!("nitpicker-reuse-baseline-{}", std::process::id()));
    let code = |name: &str, last: &str| {
        format!(
            "class {name} {{ static int total(int a, int b) {{ int sum = a + b; sum += a * 2; sum += b * 3; return {last}; }} }}"
        )
    };
    let (first, second) = (code("First", "sum"), code("Second", "sum"));
    std::fs::create_dir_all(folder.join("old")).expect("a folder");
    std::fs::write(folder.join("old/First.java"), &first).expect("a file");
    std::fs::write(folder.join("Second.java"), &second).expect("a file");
    let edited = code("First", "sum + 1");
    let request = |moved: serde_json::Value| json!({ "packages": [], "baseline": { "root": folder, "moved": moved } });
    let files = [("First.java", edited.as_str()), ("Second.java", second.as_str())];
    let moved = found(&files, &request(json!({ "First.java": "old/First.java" })));
    let is_new = found(&files, &request(json!({})));
    std::fs::remove_dir_all(&folder).expect("the folder");
    assert_eq!(moved, ["sibling-copy-edit First.java sibling-copy:First.total"]);
    assert_eq!(is_new, Vec::<String>::new());
}

#[test]
fn benchmarks_and_helpers_of_tests_are_told_apart_from_products() {
    let file = |import: &str| format!("package a;\nimport {import};\nclass A {{}}");
    let (junit, bench, list) = (
        file("org.junit.Test"),
        file("org.openjdk.jmh.annotations.Benchmark"),
        file("java.util.List"),
    );
    let files = [
        ("shop-test/src/main/java/A.java", junit.as_str()),
        ("contest/src/main/java/B.java", junit.as_str()),
        ("shop/src/main/java/C.java", bench.as_str()),
        ("shop-test/src/main/java/D.java", list.as_str()),
    ];
    let request: Request = serde_json::from_value(json!({ "packages": [] })).expect("a request");
    let answer = answer(&sources(&files), &request, &Exceptions::default());
    assert_eq!(
        answer.test_code,
        ["shop-test/src/main/java/A.java", "shop/src/main/java/C.java"]
    );
}
