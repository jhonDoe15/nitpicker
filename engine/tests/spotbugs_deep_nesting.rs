//! A method with a long `else if` chain and one with deeply nested `if`s must not make the statement patterns
//! slow: they climb to the parents of many nodes, so a step up must not cost more the deeper the node lies.
use std::fmt::Write as _;
use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn statement_patterns_stay_fast_on_deeply_nested_code() {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-deep-nesting-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mut java = String::from(
        "package p;\npublic class A {\n    int chain(int f, int x) {\n        if (x == -1) { return f; }\n",
    );
    for i in 0..3000 {
        let _ = writeln!(java, "        else if (x == {i}) {{ return f + {i}; }}");
    }
    java.push_str("        return 0;\n    }\n    int nested(int x) {\n");
    for i in 0..400 {
        let _ = writeln!(java, "        if (x > {i}) {{");
    }
    java.push_str("        x++;\n");
    for _ in 0..400 {
        java.push_str("        }\n");
    }
    java.push_str("        return x;\n    }\n}\n");
    std::fs::write(dir.join("A.java"), java).expect("write java");
    let out = dir.join("out.json");
    let started = Instant::now();
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("--spotbugs-only")
        .arg("SF_SWITCH_FALLTHROUGH")
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    let took = started.elapsed();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.success());
    assert!(took < Duration::from_secs(2), "took {took:?}");
}
