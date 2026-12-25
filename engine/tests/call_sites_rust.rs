mod rust_calls;

use rust_calls::{each, facts, facts_with, function, reason};
use serde_json::json;

#[test]
fn gives_the_constants_and_derived_values_each_call_passes() {
    let facts = facts(
        "const LIMIT: i64 = -5;\n\
         enum Mode { Fast, Slow }\n\
         fn offset(a: i64, b: &str, c: Mode) {}\n\
         fn run(order: Order) {\n\
             offset(0, \"x\", Mode::Fast);\n\
             offset(LIMIT, &order.id, other(order));\n\
         }\n",
    );
    let constant = |value: &str| json!({ "kind": "constant", "value": value });
    let args = each(&facts, "offset", "args");
    assert_eq!(
        args[0],
        json!([constant("0"), constant("\"x\""), constant("Mode::Fast")])
    );
    assert_eq!(args[1][0], constant("-5"));
    assert_eq!(args[1][1], json!({ "kind": "opaque" }));
    assert_eq!(each(&facts, "offset", "caller"), [json!("run"), json!("run")]);
}

#[test]
fn says_what_each_caller_does_with_the_result() {
    let facts = facts(
        "fn load() -> Option<u8> { None }\n\
         fn take(x: Option<u8>) {}\n\
         fn run() -> Option<u8> {\n\
             load();\n\
             let _ = load();\n\
             if load().is_some() {}\n\
             let kept = load();\n\
             take(kept);\n\
             let value = load()?;\n\
             load()\n\
         }\n",
    );
    let uses = each(&facts, "load", "uses");
    assert_eq!(uses[0], json!([]));
    assert_eq!(uses[1], json!([]));
    assert_eq!(uses[2][0]["name"], "is_some");
    assert_eq!(uses[3][0]["kind"], "passed");
    assert_eq!(uses[4][0]["name"], "?");
    assert_eq!(uses[5], json!([{ "kind": "returned" }]));
}

#[test]
fn follows_modules_imports_reexports_and_local_names() {
    let facts = facts_with(
        &[
            (
                "src/lib.rs",
                "mod code;\nuse code::read as load;\n\
                 fn run() { load(1); code::read(2); let read = read_all(); read_all(); }\n\
                 fn read_all() -> u8 { 0 }\n\
                 fn shadow(read_all: fn() -> u8) { read_all(); }\n",
            ),
            ("src/code/mod.rs", "mod read;\npub use read::read;\n"),
            ("src/code/read.rs", "pub fn read(x: u8) {}\n"),
        ],
        &[],
    );
    assert_eq!(reason(&facts, "read"), "complete");
    assert_eq!(each(&facts, "read", "line"), [json!(3), json!(3)]);
    assert_eq!(function(&facts, "read_all")["calls"].as_array().map(Vec::len), Some(2));
}

#[test]
fn sees_calls_in_macros() {
    let facts = facts(
        "fn one() -> u8 { 1 }\n\
         fn odd() -> u8 { 1 }\n\
         macro_rules! twice { ($e:expr) => { $e + $e } }\n\
         fn run() { assert_eq!(one(), 1); println!(\"{}\", one()); assert!(matches!(one(), 0 | 1)); twice!(odd()); }\n",
    );
    assert_eq!(function(&facts, "one")["calls"].as_array().map(Vec::len), Some(3));
    assert_eq!(reason(&facts, "odd"), "named in a macro");
}

#[test]
fn refuses_functions_whose_callers_cannot_all_be_seen() {
    let facts = facts(
        "fn main() {}\n\
         #[no_mangle]\n\
         fn exported() {}\n\
         extern \"C\" fn foreign() {}\n\
         fn held() {}\n\
         fn defaulted() -> u8 { 0 }\n\
         fn tested() {}\n\
         #[cfg(unix)] fn twice() {}\n\
         #[cfg(windows)] fn twice() {}\n\
         #[derive(serde::Deserialize)] struct S { #[serde(default = \"defaulted\")] a: u8 }\n\
         fn run() { let f = held; twice(); }\n\
         #[cfg(test)] mod tests { #[test] fn t() { super::tested(); } }\n",
    );
    assert_eq!(reason(&facts, "main"), "called by a framework or tool");
    assert_eq!(reason(&facts, "exported"), "annotated");
    assert_eq!(reason(&facts, "foreign"), "called from outside Rust");
    assert_eq!(reason(&facts, "held"), "used as a value");
    assert_eq!(reason(&facts, "defaulted"), "named in a string");
    assert_eq!(reason(&facts, "tested"), "only tests call it");
    assert_eq!(reason(&facts, "twice"), "declared more than once");
}

#[test]
fn lists_library_functions_called_and_leaves_unread_files_unknown() {
    let facts = facts_with(
        &[
            (
                "src/lib.rs",
                "mod broken;\nfn f() {}\npub fn api() {}\nfn run() { std::fs::read(\"a\"); }\n",
            ),
            ("src/broken.rs", "fn g( { f(); }"),
        ],
        &[("--published", "src/lib.rs")],
    );
    assert_eq!(reason(&facts, "f"), "named by a file that was not read");
    assert_eq!(reason(&facts, "api"), "published");
    assert_eq!(facts["handBacks"][0]["file"], "src/broken.rs");
    let library = &facts["library"][0];
    assert_eq!(
        (&library["package"], &library["member"]),
        (&json!("std"), &json!("fs::read"))
    );
}
