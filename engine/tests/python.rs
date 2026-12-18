use serde_json::{Value, json};
use std::{fs, process::Command};

fn engine(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

const RULE: &str = "tests/fixtures/python/print.yaml";

#[test]
fn python_examples() {
    engine(&["test-rules", RULE]);
    let rules: Value = serde_json::from_str(&engine(&[
        "list-rules",
        "--language",
        "python",
        "--custom-rules",
        RULE,
        "--json",
    ]))
    .unwrap();
    assert_eq!(rules[0]["language"], "python");
}

fn analyze(source: &str, target: &str) -> Value {
    let dir = std::env::temp_dir().join(format!(
        "python-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("unit.py");
    fs::write(&file, source).unwrap();
    let listing = dir.join("files");
    fs::write(&listing, "unit.py\n").unwrap();
    let output = engine(&[
        "python",
        "--root",
        dir.to_str().unwrap(),
        "--files",
        listing.to_str().unwrap(),
        "--target-version",
        target,
        "--custom-rules",
        RULE,
    ]);
    fs::remove_dir_all(dir).unwrap();
    serde_json::from_str(&output).unwrap()
}

#[test]
fn valid_tree_only() {
    for source in ["print(1)\ndef broken(:", "print(1)\n#\0", "print(1)\ntype Alias = int"] {
        let result = analyze(source, "py311");
        assert_eq!(result["schemaVersion"], 1);
        assert_eq!(result["findings"].as_array().unwrap().len(), 1);
        assert_eq!(result["findings"][0]["rule"], "rules-skipped");
        assert_eq!(result["functions"], json!([]));
        for key in ["classes", "imports", "canonical"] {
            assert_eq!(result[key], json!({}));
        }
    }
}

#[test]
fn positions_and_canonical_function() {
    let source = "@logged\r\ndef f[T](x:T):\r\n\t'doc'\r\n\tmatch x:\r\n\t\tcase _: s = f'😀{x}'; print(s)\r\n";
    let result = analyze(source, "py312");
    assert_eq!(
        result["findings"],
        json!([{"file":"unit.py","rule":"custom/no-print","message":"Use a logger.",
 "line":5,"column":25,"endLine":5,"endColumn":33}])
    );
    assert_eq!(
        result["functions"][0],
        json!({"file":"unit.py","name":"f","start":1,"definition":2,
 "bodyStart":3,"end":5,"lines":4,"statements":3,"maxControlNesting":1,"parameters":1,"complexity":1,"overload":false})
    );
    let simple = analyze("def f(x,):\n    'doc'\n    return g(x,);\n", "py312");
    assert_eq!(
        simple["canonical"]["unit.py"]["1"]["tokens"],
        json!(["def", "f", "(", "x", ")", ":", "return", "g", "(", "x", ")"])
    );
}

#[test]
fn class_imports_are_breadth_first() {
    let result = analyze("if flag:\n import a\nelse:\n import b\ndef f():\n import c\n", "py312");
    assert_eq!(
        result["classes"]["unit.py"]["imports"],
        json!([
 {"module":"a","asname":null},{"module":"b","asname":null},{"module":"c","asname":null}])
    );
}
