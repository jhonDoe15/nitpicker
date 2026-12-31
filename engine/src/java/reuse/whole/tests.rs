//! The rules over small projects.
use super::functions::{self, checked, checked_after};
use super::{Request, Source, answer};
use crate::project::exceptions::Exceptions;
use serde_json::json;
use serde_json::value::RawValue;

fn sources(files: &[(&str, &str)]) -> Vec<Source> {
    let source = |(file, text): &(&str, &str)| Source {
        display: (*file).to_string(),
        module: String::new(),
        functions: None,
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

const COPIED: &str = "int total(int[] prices, int tax) { int sum = 0; for (int price : prices) { if (price > 0) { sum += price * tax; } else { sum -= price; } } if (sum > LIMIT) { return LIMIT; } return sum; }";

fn copies(limit: &str) -> [(&'static str, String); 2] {
    let class = |name: &str, code: &str| format!("package a;\nclass {name} {{ {code} }}");
    [
        ("a/First.java", class("First", COPIED)),
        ("a/Second.java", class("Second", &COPIED.replace("price > 0", limit))),
    ]
}

fn lines_of(files: &[(&str, &str)], test_code: &[&str], exceptions: &serde_json::Value) -> Vec<String> {
    let test_code: Vec<String> = test_code.iter().map(ToString::to_string).collect();
    let exceptions = Exceptions::read(exceptions).expect("exceptions");
    let found = checked(sources(files), &test_code, &exceptions);
    assert_eq!(found.unread, []);
    assert_eq!((found.near_duplicate_failure, found.condition_failure), (None, None));
    found.lines
}

#[test]
fn copied_functions_are_found_but_not_among_test_code_or_where_the_policy_accepts_them() {
    let copies = copies("price > 1");
    let files = [(copies[0].0, copies[0].1.as_str()), (copies[1].0, copies[1].1.as_str())];
    let found = lines_of(&files, &[], &json!([]));
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("{\"nearDuplicate\":{\"path\":\"a/Second.java\""),
        "{}",
        found[0]
    );
    assert_eq!(
        lines_of(&files, &["a/First.java", "a/Second.java"], &json!([])),
        Vec::<String>::new()
    );
    let excepted = json!([{ "rule": "near-duplicate", "paths": ["a/**"] }]);
    assert_eq!(lines_of(&files, &[], &excepted), Vec::<String>::new());
}

#[test]
fn a_condition_points_to_its_function_by_number() {
    let source = "class A { int a() { return 1; } boolean b(int n) { if (n > 5) { return true; } if (n > 7) { return false; } return true; } }";
    let found = lines_of(&[("A.java", source)], &[], &json!([]));
    assert_eq!(found[0], "{\"function\":1,\"file\":\"A.java\",\"name\":\"A.b(int)\"}");
    assert!(
        found[1].starts_with("{\"condition\":{\"rule\":\"decided-condition\",\"unit\":1,"),
        "{}",
        found[1]
    );
    let excepted = json!([{ "rule": "decided-condition", "paths": ["A.java"] }]);
    assert_eq!(lines_of(&[("A.java", source)], &[], &excepted), Vec::<String>::new());
}

#[test]
fn the_functions_of_a_kotlin_file_come_with_its_line() {
    let name = json!({ "kind": "name", "value": "n", "binding": "bound", "text": "n", "children": [] });
    let number = json!({ "kind": "literal", "value": "5", "literal": "number", "text": "5", "children": [] });
    let none = json!({ "kind": "none", "children": [] });
    let check = |line: i64, leaves: &str| {
        let above =
            json!({ "kind": "binary", "value": ">", "text": "n > 5", "start": line, "children": [name, number] });
        let left = json!({ "kind": "block", "children": [{ "kind": leaves, "children": [number] }] });
        json!({ "kind": "if", "children": [above, left, none] })
    };
    let typed = json!({ "kind": "type", "value": "Int", "children": [] });
    let parameters = json!({ "kind": "parameters", "children": [{ "kind": "parameter", "children": [typed, name] }] });
    let body = json!({ "kind": "block", "children": [check(2, "return"), check(3, "throw")] });
    let tree = json!({ "kind": "function", "children": [none, parameters, body] });
    let function = json!({ "name": "f(Int)", "start": 1, "end": 3, "tokens": 9, "final": true, "tree": tree });
    let found = checked(vec![read_by_caller("a.kt", &[function])], &[], &Exceptions::default());
    assert_eq!(found.unread, []);
    assert_eq!(found.lines[0], "{\"function\":0,\"file\":\"a.kt\",\"name\":\"f(Int)\"}");
    assert_eq!(found.lines.len(), 2);
}

#[test]
fn a_file_that_nests_too_deep_is_named_and_the_others_are_checked() {
    let deep = format!("class D {{ int d = {}1{}; }}", "(".repeat(30_000), ")".repeat(30_000));
    let checked_code =
        "class A { boolean b(int n) { if (n > 5) { return true; } if (n > 7) { return false; } return true; } }";
    let files = [("D.java", deep.as_str()), ("A.java", checked_code)];
    let found = checked(sources(&files), &[], &Exceptions::default());
    let unread: Vec<&str> = found.unread.iter().map(|unread| unread.file.as_str()).collect();
    assert_eq!(unread, ["D.java"]);
    assert_ne!(found.unread[0].reason, "");
    assert_eq!(found.lines.len(), 2);
}

/// A file whose functions come with its line, in JSON.
fn read_by_caller(file: &str, functions: &[serde_json::Value]) -> Source {
    let written: Vec<Box<RawValue>> = functions
        .iter()
        .map(|function| RawValue::from_string(function.to_string()).expect("JSON"))
        .collect();
    let given: Vec<&RawValue> = written.iter().map(|function| &**function).collect();
    Source {
        display: file.to_string(),
        module: String::new(),
        text: String::new(),
        functions: Some(functions::given(&given, file)),
    }
}

#[test]
fn a_tree_kept_in_memory_gives_the_findings_of_the_same_tree_in_json() {
    let source = "class A { volatile int seen; final int size; static final int LIMIT = 5;
        private static boolean isBig(int n) { return n > LIMIT; }
        boolean b(int n) { if (isBig(n)) { return true; } if (n > 7) { return false; } return !(n != 3); }
        boolean c() { if (seen > 5) { return true; } if (seen > 7) { return false; } return size > 1; }
        boolean d(String s, java.util.List<String> l) { if (s.length() < 0) { return true; } return l.indexOf(s) > 0; }
        int e(int a, int b, Object o) { if (o == null) { return 1; } if (a - b > 0) { return 1; } else { return 1; } }
        int g(int n, boolean a, boolean b) { if (a) { int twice = n * 2; return twice + 1; } else if (b) {
            int twice = n * 2; return twice + 1; } else { return n; } }
        boolean f(char c, long l) { return c == 'x' && c == 'y' || l > 10L && l < 3L || \"\u{10fffd}\".equals(\"\"); } }";
    let units = crate::java::reuse::parse_units(source, "A.java").expect("units");
    let written: Vec<serde_json::Value> = units
        .iter()
        .map(|unit| serde_json::to_value(unit).expect("JSON"))
        .collect();
    let by_caller = checked(vec![read_by_caller("A.java", &written)], &[], &Exceptions::default());
    let found = lines_of(&[("A.java", source)], &[], &json!([]));
    assert_eq!(found, by_caller.lines);
    assert!(
        !found.iter().any(|line| line.contains("A.c()")),
        "a volatile field: {found:?}"
    );
    for rule in ["decided-condition", "duplicate-branch", "integer-slip", "result-slip"] {
        assert!(found.iter().any(|line| line.contains(rule)), "{rule} in {found:?}");
    }
}

#[test]
fn a_character_that_stands_for_half_a_pair_inside_the_engine_keeps_its_spelling() {
    let name = "\u{10fffd}";
    let code = |condition: &str| {
        format!(
            "class A {{ boolean b(String s, int n) {{ if (s.equals(\"{name}\") && n > 5) {{ return true; }} {condition} return true; }} }}"
        )
    };
    let source = code(&format!("if (s.equals(\"{name}\") && n > 7) {{ return false; }}"));
    let found = lines_of(&[(&format!("{name}.java"), &source)], &[], &json!([]));
    assert!(found[0].contains(&format!("\"file\":\"{name}.java\"")), "{}", found[0]);
    assert!(found[1].contains(name), "{}", found[1]);
}

#[test]
fn functions_that_are_no_functions_are_unread_and_so_is_a_kotlin_file_without_any() {
    let broken = json!({ "name": "f()", "start": 1, "end": 1, "tokens": 3, "final": true, "tree": { "kind": 3 } });
    let mut bare = sources(&[("b.kt", "fun f() {}")]);
    bare.push(read_by_caller("a.kt", &[broken]));
    let found = checked(bare, &[], &Exceptions::default());
    let unread: Vec<&str> = found.unread.iter().map(|unread| unread.file.as_str()).collect();
    assert_eq!(unread, ["b.kt", "a.kt"]);
    assert_eq!(found.unread[0].reason, "a Kotlin file comes without its functions");
    assert_eq!(found.functions, 0);
}

const DECIDED: &str = "boolean b(int n) { if (n > 5) { return true; } if (n > 7) { return false; } return true; }";

#[test]
fn copies_and_conditions_are_found_in_one_call_and_the_conditions_still_know_their_function() {
    let copies = copies("price > 1");
    let second = copies[1]
        .1
        .replace("class Second {", &format!("class Second {{ {DECIDED}"));
    let found = lines_of(&[(copies[0].0, &copies[0].1), (copies[1].0, &second)], &[], &json!([]));
    let heads: Vec<&str> = found.iter().filter_map(|line| line.get(..16)).collect();
    assert_eq!(
        heads,
        ["{\"nearDuplicate\"", "{\"function\":1,\"f", "{\"condition\":{\"r"]
    );
    assert!(found[1].contains("\"name\":\"Second.b(int)\""), "{}", found[1]);
}

#[test]
fn the_conditions_are_checked_after_a_search_that_failed_with_the_trees_in_hand() {
    let source = format!("class A {{ {DECIDED} }}");
    let files = sources(&[("A.java", source.as_str())]);
    let found = checked_after(
        |read, _| panic!("{} functions", read.len()),
        files,
        &[],
        &Exceptions::default(),
    );
    assert!(
        found
            .near_duplicate_failure
            .is_some_and(|reason| reason.contains("1 functions"))
    );
    assert_eq!(found.condition_failure, None);
    assert_eq!(found.lines.len(), 2);
}
