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

fn analyze(source: &str) -> Value {
    analyze_as("unit.py", source.as_bytes())
}

fn analyze_as(name: &str, source: &[u8]) -> Value {
    let dir = std::env::temp_dir().join(format!(
        "python-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    fs::write(&file, source).unwrap();
    let listing = dir.join("files");
    fs::write(&listing, format!("{name}\n")).unwrap();
    let output = engine(&[
        "python",
        "--root",
        dir.to_str().unwrap(),
        "--files",
        listing.to_str().unwrap(),
        "--custom-rules",
        RULE,
    ]);
    fs::remove_dir_all(dir).unwrap();
    serde_json::from_str(&output).unwrap()
}

#[test]
fn valid_tree_only() {
    for source in ["print(1)\ndef broken(:", "print(1)\n#\0"] {
        let result = analyze(source);
        assert_eq!(result["schemaVersion"], 1);
        assert_eq!(result["findings"].as_array().unwrap().len(), 1);
        assert_eq!(result["findings"][0]["rule"], "rules-skipped");
        assert_eq!(result["functions"], json!([]));
        for key in ["classes", "imports"] {
            assert_eq!(result[key], json!({}));
        }
    }
}

#[test]
fn positions_count_utf16_columns_and_crlf_lines() {
    let source = "@logged\r\ndef f[T](x:T):\r\n\t'doc'\r\n\tmatch x:\r\n\t\tcase _: s = f'😀{x}'; print(s)\r\n";
    let result = analyze(source);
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
}

#[test]
fn class_imports_are_breadth_first() {
    let result = analyze("if flag:\n import a\nelse:\n import b\ndef f():\n import c\n");
    assert_eq!(
        result["classes"]["unit.py"]["imports"],
        json!([
 {"module":"a","asname":null},{"module":"b","asname":null},{"module":"c","asname":null}])
    );
}

#[test]
fn a_lambda_in_an_elif_belongs_to_that_line() {
    let result = analyze("if a:\n    pass\nelif any(lambda x: x):\n    pass\n");
    assert_eq!(result["functions"][0]["statementLine"], 3);
}

#[test]
fn a_package_exports_the_names_of_its_list() {
    let result = analyze_as("__init__.py", b"__all__ = ['rate', 1]\n");
    assert_eq!(result["imports"]["__init__.py"][0]["names"], json!(["rate"]));
}

#[test]
fn coding_comments_are_read_as_python_reads_them() {
    for source in [
        "x = 1\n# coding: nope\ndef f(): pass\n",
        "'''doc\n# encoding: the one used'''\ndef f(): pass\n",
        "# -*- coding: latin-1-unix -*-\ndef f(): pass\n",
        "# coding: cp437\ndef f(): pass\n",
        "# coding: U8\ndef f(): pass\n",
    ] {
        let result = analyze(source);
        assert_eq!(result["findings"], json!([]), "{source}");
        assert_eq!(result["functions"][0]["name"], "f", "{source}");
    }
    let latin = b"# Unicode file (coding below) -*- coding: latin-1 -*-\ndef f(): return '\xe9'\n";
    assert_eq!(analyze_as("unit.py", latin)["findings"], json!([]));
}

#[test]
fn a_lambda_that_starts_a_tuple_is_not_named_after_the_target() {
    let result = analyze("d = lambda: 1, 2\n");
    assert_eq!(result["functions"][0]["name"], "<lambda>");
}

#[test]
fn a_pattern_ignores_trailing_commas_comments_and_backslashes() {
    let result = analyze("print(\n    x,\n)\nprint(\n    x  # why\n)\nprint(\\\n x)\n");
    assert_eq!(result["findings"].as_array().unwrap().len(), 3);
}
