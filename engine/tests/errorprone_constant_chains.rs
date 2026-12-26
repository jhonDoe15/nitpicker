//! Constants built from the one before use it twice. Each must be worked out once, so a long chain costs no more
//! than its length.
use std::process::Command;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(60);

/// 40 constants, each made by `step` from uses of the one before, which `step` writes `$`.
fn chain(kind: &str, seed: &str, modifiers: &str, step: &str) -> String {
    (1..=40).fold(format!("{modifiers} {kind} C0 = {seed};\n"), |lines, at| {
        format!(
            "{lines}{modifiers} {kind} C{at} = {};\n",
            step.replace('$', &format!("C{}", at - 1))
        )
    })
}

fn ends(case: &str, rules: &str, source: &str) {
    let root = std::env::temp_dir().join(format!("nitpicker-constant-chain-{case}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("dir");
    std::fs::write(root.join("A.java"), source).expect("source");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", rules, "--out"])
        .arg(root.join("out.json"))
        .spawn()
        .expect("engine runs");
    let start = Instant::now();
    let status = loop {
        if let Some(status) = engine.try_wait().expect("status") {
            break status;
        }
        if start.elapsed() > LIMIT {
            engine.kill().expect("kill");
            panic!("{case} did not end");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let _ = std::fs::remove_dir_all(&root);
    assert!(status.success(), "{case}");
}

#[test]
fn a_chain_of_constant_fields_ends() {
    let fields = chain("int", "1", "static final", "$ + $");
    ends(
        "fields",
        "_ErrorProne",
        &format!("class A {{\n{fields}boolean f(int x) {{ return x == C40; }}\n}}\n"),
    );
}

#[test]
fn chains_of_constant_locals_end() {
    let shapes = [
        ("int", "1", "$ + $"),
        ("long", "1", "(long) $ + (int) $"),
        ("int", "1", "$ > 0 ? $ : $"),
        ("String", "\"a\"", "$ + $"),
    ];
    for (at, (kind, seed, step)) in shapes.into_iter().enumerate() {
        let locals = chain(kind, seed, "final", step);
        let source = format!("class A {{\nboolean f({kind} x) {{\n{locals}return x == C40;\n}}\n}}\n");
        for rules in ["_ErrorProne", "_SpotBugs"] {
            ends(&format!("locals-{at}{rules}"), rules, &source);
        }
    }
}

#[test]
fn a_chain_of_constant_texts_stops_at_a_length() {
    let fields = chain("String", "\"a\"", "static final", "$ + $");
    let source = format!("class A {{\n{fields}boolean f(String x) {{ return x == C40; }}\n}}\n");
    for rules in ["_ErrorProne", "_SpotBugs"] {
        ends(&format!("texts{rules}"), rules, &source);
    }
}
