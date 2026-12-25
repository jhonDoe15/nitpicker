//! A variable can be given a value that reads the variable itself, and one variable can be used many times on the
//! way to another. Every rule must still end, soon.
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(60);

fn ends(case: &str, file: &str, source: &str) {
    let dir: PathBuf = std::env::temp_dir().join(format!("nitpicker-self-reading-{case}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join(file), source).expect("source");
    let list = dir.join("files.tsv");
    std::fs::write(&list, format!("{}\t{file}", dir.join(file).display())).expect("list");
    let out = std::fs::File::create(dir.join("out.json")).expect("out");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--files"])
        .arg(&list)
        .stdout(out)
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
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.success(), "{case}");
}

/// 40 constants, each made by `step` from two uses of the one before, which `step` writes `$`.
fn doubled(seed: &str, step: &str) -> String {
    let steps: String = (1..=40)
        .map(|at| format!("const a{at} = {};\n", step.replace('$', &format!("a{}", at - 1))))
        .collect();
    format!("const a0 = {seed};\n{steps}export const found = new RegExp(a40);\n")
}

#[test]
fn a_pattern_built_from_a_variable_that_reads_itself_ends() {
    let added =
        "export function f(xs: string[]) {\n  for (const y of xs) {\n    var p = p + y;\n    new RegExp(p);\n  }\n}\n";
    ends("added", "a.ts", added);
    ends(
        "template",
        "b.ts",
        "export function f() { var x = `${x}a`; return new RegExp(x); }\n",
    );
    ends(
        "alone",
        "c.ts",
        "export function g() { var x = x; return new RegExp(x); }\n",
    );
    ends(
        "pair",
        "d.ts",
        "export function h() { var x = y + \"a\"; var y = x + \"b\"; return new RegExp(x); }\n",
    );
}

#[test]
fn variables_built_from_each_other_are_worked_out_once() {
    let pair = "export function C() { var X = new Y(X); var Y = X; return <X key=\"a\" value={X} />; }\n";
    ends("element", "e.tsx", pair);
    ends("texts", "f.ts", &doubled("\"a\"", "$ + $"));
    ends("numbers", "g.ts", &doubled("1", "$ + $"));
}

#[test]
fn values_that_double_with_every_step_end() {
    let shapes = [
        ("list", "[\"a\"]", "[$, $]"),
        ("spread", "[\"a\"]", "[...$, ...$]"),
        ("object", "{ k: 1 }", "{ l: $, r: $ }"),
        ("list-concat", "[\"a\"]", "$.concat($)"),
        ("text-concat", "\"a\"", "$.concat($)"),
        ("raw", "\"a\"", "String.raw`${$}${$}`"),
        ("joined", "\"a\"", "[$, $].join(\"\")"),
    ];
    for (case, seed, step) in shapes {
        ends(case, "h.ts", &doubled(seed, step));
    }
}
