//! Constants built from the one before use it twice. Each must be worked out once, so a long chain costs no more
//! than its length.
use std::process::Command;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(60);

fn chain(kind: &str, seed: &str, modifiers: &str) -> String {
    (1..=40).fold(format!("{modifiers} {kind} C0 = {seed};\n"), |lines, step| {
        format!("{lines}{modifiers} {kind} C{step} = C{} + C{};\n", step - 1, step - 1)
    })
}

fn ends(case: &str, source: &str) {
    let root = std::env::temp_dir().join(format!("nitpicker-constant-chain-{case}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("dir");
    std::fs::write(root.join("A.java"), source).expect("source");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--out"])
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
    let fields = chain("int", "1", "static final");
    ends("fields", &format!("class A {{\n{fields}boolean f(int x) {{ return x == C40; }}\n}}\n"));
}

#[test]
fn a_chain_of_constant_locals_ends() {
    let locals = chain("int", "1", "final");
    ends("locals", &format!("class A {{\nboolean f(int x) {{\n{locals}return x == C40;\n}}\n}}\n"));
}
