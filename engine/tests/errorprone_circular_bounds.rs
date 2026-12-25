//! `javac` refuses type variables that are bounded by each other, but a half-edited file can hold them: every
//! check has to end on them.
use std::process::Command;

fn ends(case: &str, source: &str) {
    let root = std::env::temp_dir().join(format!("nitpicker-circular-bounds-{case}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("dir");
    std::fs::write(root.join("S.java"), source).expect("source");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&root);
    assert!(status.success(), "{case}");
}

fn ignored_call(parameters: &str) -> String {
    format!(
        "package p;\nclass S {{\n  interface F<T> {{ T a(T t); }}\n  <{parameters}> void m(A t) {{\n    F<A> g = x -> x;\n    g.a(t);\n  }}\n}}\n"
    )
}

#[test]
fn an_ignored_call_on_variables_bounded_by_each_other_ends() {
    ends("pair", &ignored_call("A extends B, B extends A"));
}

#[test]
fn an_ignored_call_on_a_variable_bounded_by_itself_ends() {
    ends("alone", &ignored_call("A extends A"));
}
