use std::path::Path;
use std::process::Command;

fn rows(case: &str, rule: &str) -> Vec<(u64, String, String, u64)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-conditions");
    let out = std::env::temp_dir().join(format!("nitpicker-{case}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root)
        .args([
            "--rules",
            "_SpotBugs",
            "--spotbugs-exact",
            "--spotbugs-only",
            rule,
            "--out",
        ])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    std::fs::remove_file(out).unwrap();
    let mut rows = Vec::new();
    for finding in report["findings"].as_array().unwrap() {
        let file = Path::new(finding["file"].as_str().unwrap());
        assert_eq!(file.file_name().unwrap().to_str().unwrap(), format!("{case}.java"));
        let label = finding["data"]["arguments"][0].as_str().unwrap();
        assert_eq!(finding["data"]["symbol"], format!("function:{label}"));
        assert_eq!(finding["data"]["arguments"], serde_json::json!([label]));
        assert_eq!(finding["rule"], rule);
        rows.push((
            finding["line"].as_u64().unwrap(),
            label.to_owned(),
            finding["message"].as_str().unwrap().to_owned(),
            finding["data"]["priority"].as_u64().unwrap(),
        ));
    }
    rows.sort();
    rows
}

#[test]
fn wrong_loop_counter() {
    let expected = [
        (3, "Loops.count(int, int, int[])"),
        (9, "Loops.array(int, int[])"),
        (16, "Loops.down(int)"),
        (47, "Loops.adjacent(int)"),
        (57, "Loops.prior(int)"),
    ]
    .map(|(line, label)| {
        let message = format!("Complicated, subtle or wrong increment in for-loop {label}");
        (line, label.to_owned(), message, 2)
    });
    assert_eq!(rows("Loops", "QF_QUESTIONABLE_FOR_LOOP"), expected);
}

#[test]
fn boolean_assignments_in_conditions() {
    let row = |line, label: &str| {
        let message = format!("{label} assigns boolean literal in boolean expression");
        (line, label.to_owned(), message, 1)
    };
    let mut expected = [5, 6, 7, 8, 9, 10, 11, 21, 22, 25]
        .map(|line| row(line, "Flags.test(boolean, boolean, int)"))
        .to_vec();
    expected.push(row(31, "Flags.repeat(boolean)"));
    expected.push(row(35, "Flags.nested(boolean, boolean)"));
    expected.push(row(38, "Flags.nested(boolean, boolean)"));
    assert_eq!(rows("Flags", "QBA_QUESTIONABLE_BOOLEAN_ASSIGNMENT"), expected);
}

const CIRCLE_A: &str = "package p;
public class A {
    int left;
    final B b = new B();
    int walk(int depth) {
        if (left == 1) {
            b.step(depth);
            if (left == 1) {
                return 2;
            }
        }
        return depth;
    }
    int back(int depth) {
        return depth == 0 ? 0 : b.step(depth - 1);
    }
}
";

fn ends(case: &str, files: &[(&str, &str)]) {
    let root = std::env::temp_dir().join(format!("nitpicker-circle-{case}-{}", std::process::id()));
    std::fs::create_dir_all(root.join("p")).unwrap();
    for (name, source) in files {
        std::fs::write(root.join("p").join(name), source).unwrap();
    }
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    std::fs::remove_dir_all(&root).unwrap();
    assert!(status.success(), "{case}");
}

#[test]
fn a_circle_of_calls_through_other_files_ends() {
    let back = "package p;\npublic class B {\n    A a;\n    int step(int depth) {\n        return depth == 0 ? 0 : a.back(depth - 1);\n    }\n}\n";
    let storing = back.replace(
        "int step(int depth) {\n",
        "int step(int depth) {\n        a.left = depth;\n",
    );
    let on = back.replace("A a;", "C c;").replace("a.back(", "c.on(");
    let third = "package p;\npublic class C {\n    A a;\n    int on(int depth) {\n        return depth == 0 ? 0 : a.back(depth - 1);\n    }\n}\n";
    ends("two", &[("A.java", CIRCLE_A), ("B.java", back)]);
    ends("storing", &[("A.java", CIRCLE_A), ("B.java", &storing)]);
    ends("three", &[("A.java", CIRCLE_A), ("B.java", &on), ("C.java", third)]);
}
