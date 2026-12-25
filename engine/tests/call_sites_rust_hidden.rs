mod rust_calls;

use rust_calls::{each, facts, facts_with, reason};
use serde_json::{Value, json};

fn lines(facts: &Value, name: &str) -> Vec<Value> {
    each(facts, name, "line")
}

#[test]
fn keeps_calls_through_unusual_paths() {
    let found = facts(
        "mod a { pub fn f(n: u8) {} }\n\
         mod b { pub use crate::a::f as g; }\n\
         mod str { pub fn cut(n: u8) {} }\n\
         use b::g as h;\n\
         fn t<T>() {}\n\
         fn run(o: Option<fn()>) {\n\
             h(2);\n\
             str::cut(1);\n\
             if let Some(t) = o { t(); } else { t::<u8>(); }\n\
             run!(t::<u32>());\n\
             run!(h(3));\n\
         }\n",
    );
    assert_eq!(lines(&found, "cut"), [json!(8)]);
    assert_eq!(reason(&found, "f"), "named in a macro");
    assert_eq!(lines(&found, "f"), [json!(7)]);
    assert_eq!(reason(&found, "t"), "named in a macro");
    assert_eq!(lines(&found, "t"), [json!(9)]);
}

#[test]
fn leaves_unknown_what_another_crate_name_or_module_file_hides() {
    let lib = "[package]\nname = \"my-util\"\nversion = \"0.1.0\"\n[lib]\nname = \"util\"\n";
    let renamed = facts_with(
        &[
            ("Cargo.toml", lib),
            ("src/lib.rs", "pub fn f() {}\n"),
            ("src/main.rs", "fn main() { util::f(); }\n"),
        ],
        &[],
    );
    assert_eq!(reason(&renamed, "f"), "a use of it does not resolve");
    let platforms = facts_with(
        &[
            (
                "src/lib.rs",
                "#[cfg(windows)]\n#[path = \"win.rs\"]\nmod imp;\n#[cfg(unix)]\n#[path = \"nix.rs\"]\nmod imp;\n\
                 fn run() { imp::f(); }\n",
            ),
            ("src/win.rs", "pub fn f() {}\n"),
            ("src/nix.rs", "pub fn f() {}\n"),
        ],
        &[],
    );
    let reasons: Vec<&Value> = platforms["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .map(|it| &it["incomplete"])
        .collect();
    assert!(reasons.contains(&&json!("its module is not found")), "{platforms:#}");
}

#[test]
fn keeps_same_named_functions_of_separate_crates_apart() {
    let found = facts_with(
        &[
            ("src/lib.rs", "pub fn setup() {}\nfn run() { setup(); }\n"),
            ("src/main.rs", "fn setup() {}\nfn main() { setup(); demo::setup(); }\n"),
        ],
        &[],
    );
    let setups: Vec<(&Value, usize, &Value)> = found["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .filter(|it| it["name"] == "setup")
        .map(|it| {
            (
                &it["file"],
                it["calls"].as_array().expect("calls").len(),
                &it["incomplete"],
            )
        })
        .collect();
    assert_eq!(
        setups,
        [
            (&json!("src/lib.rs"), 2, &Value::Null),
            (&json!("src/main.rs"), 1, &Value::Null)
        ],
        "{found:#}"
    );
    assert_eq!(found["library"], json!([]));
}

#[test]
fn follows_results_through_tails_patterns_and_shadowing() {
    let found = facts(
        "fn tail() -> u8 { 1 }\n\
         fn other() -> u8 { 2 }\n\
         fn none() -> Option<u8> { None }\n\
         fn bound() -> u8 { 3 }\n\
         fn pick(c: bool) -> u8 {\n\
             if c { tail() } else { 0 } // last\n\
         }\n\
         fn run(c: bool) -> u8 {\n\
             let None = none() else { return 0 };\n\
             match other() { 0 => {} n => {} }\n\
             let x = bound();\n\
             let x = 5u8;\n\
             x.count_ones();\n\
             0\n\
         }\n",
    );
    assert_eq!(each(&found, "tail", "uses"), [json!([{ "kind": "returned" }])]);
    assert_eq!(
        each(&found, "none", "uses"),
        [json!([{ "kind": "check", "against": null }])]
    );
    assert_eq!(each(&found, "other", "uses"), [json!([{ "kind": "opaque" }])]);
    assert_eq!(each(&found, "bound", "uses"), [json!([])]);
}

#[test]
fn gives_no_constant_to_a_name_that_may_hold_another_value() {
    let found = facts(
        "const N: u8 = 1;\n\
         #[cfg(unix)]\nconst M: u8 = 5;\n\
         #[cfg(not(unix))]\nconst M: u8 = 1;\n\
         fn f(n: u8) {}\n\
         fn run() {\n\
             const N: u8 = 5;\n\
             f(N);\n\
             f(M);\n\
         }\n",
    );
    let opaque = json!([{ "kind": "opaque" }]);
    assert_eq!(each(&found, "f", "args"), [opaque.clone(), opaque]);
}

#[test]
fn keeps_names_bound_inside_macros_and_type_parameters_out() {
    let found = facts(
        "fn part() {}\n\
         fn new() {}\n\
         fn run<T: Default>(all: &[u8], x: Option<u8>) {\n\
             assert!(all.iter().all(|part| *part > 0));\n\
             matches!(x, Some(part) if part > 0);\n\
             T::new();\n\
         }\n",
    );
    assert_eq!(reason(&found, "part"), "complete");
    assert_eq!(reason(&found, "new"), "complete");
}
