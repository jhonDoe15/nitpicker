//! Plugin rules get the same tools as declarative ones: `test-rules` runs their examples through the plugin (a
//! plugin that stops on an example fails that example with the plugin's message), `check-rules` names each plugin
//! and the interface version it is built for, and `tree --plugin-view` prints a file as a plugin reads it.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn engine(args: &[&str], folder: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(args).current_dir(folder).output().expect("engine")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A fresh folder holding `plugins/` with the guard-clause plugin and the module `extra` (WAT) as `plugins/extra.wasm`,
/// and `rules/` with the rule files given.
fn project(name: &str, extra: &str, rules: &[(&str, String)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("plugin-rule-tools-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("plugins")).expect("plugins");
    std::fs::create_dir_all(root.join("rules")).expect("rules");
    std::fs::copy(format!("{FIXTURES}/plugins/max-guard-clauses.wasm"), root.join("plugins/max-guard-clauses.wasm")).expect("plugin");
    if !extra.is_empty() {
        std::fs::write(root.join("plugins/extra.wasm"), wat::parse_str(extra).expect("wat")).expect("extra");
    }
    for (file, body) in rules {
        std::fs::write(root.join("rules").join(file), body).expect("rule");
    }
    root
}

const GUARDS: &str = "function f(a) { if (a) return 1; if (a) return 2; if (a) return 3; if (a) return 4; if (a) return 5; return 6; }";

fn guard_rule(valid: &[&str], invalid: &[&str]) -> String {
    let list = |items: &[&str]| items.iter().map(|item| format!("    - {item:?}\n")).collect::<String>();
    format!(
        "id: max-guard-clauses\nlanguage: typescript\nmessage: \"$NAME has $COUNT guard clauses\"\nmatch:\n  kind: FunctionDeclaration\n\
         plugin: ../plugins/max-guard-clauses.wasm\nexamples:\n  valid:\n{}  invalid:\n{}",
        list(valid),
        list(invalid)
    )
}

const TRAPS: &str = r#"(module
  (memory (export "memory") 1)
  (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
  (func (export "nitpicker:rule/rule@1.0.0#check") (param i32) (result i32) unreachable))"#;

const NO_CHECK: &str = r#"(module
  (memory (export "memory") 1)
  (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024)))"#;

fn extra_rule(id: &str, examples: usize) -> String {
    let invalid: String = (0..examples).map(|at| format!("    - \"function f{at}() {{}}\"\n")).collect();
    format!("id: {id}\nlanguage: typescript\nmessage: stopped\nmatch:\n  kind: FunctionDeclaration\nplugin: ../plugins/extra.wasm\nexamples:\n  invalid:\n{invalid}")
}

#[test]
fn a_plugin_rule_whose_examples_hold_passes() {
    let root = project("passing", "", &[("guards.yaml", guard_rule(&["function f(a) { if (a) return 1; return 2; }"], &[&format!("/*^*/{GUARDS}")]))]);
    let output = engine(&["test-rules", "rules"], &root);
    assert_eq!(text(&output.stdout), "");
    assert!(text(&output.stderr).ends_with("2 examples, 0 failed\n"), "{}", text(&output.stderr));
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn failing_examples_of_a_plugin_rule_are_one_line_each() {
    let missed = format!("{GUARDS}\n/*^*/function h() {{}}");
    let rule = guard_rule(&[&GUARDS.replace("function f", "function g")], &["function f(a) { return 1; }", &missed]);
    let root = project("failing", "", &[("guards.yaml", rule)]);
    let output = engine(&["test-rules", "rules"], &root);
    let expected = "rules/guards.yaml: max-guard-clauses: invalid example 1: gives no finding\n\
        rules/guards.yaml: max-guard-clauses: invalid example 2: gives no finding at the marker at 2:6 (found at 1:1)\n\
        rules/guards.yaml: max-guard-clauses: valid example 1: gives a finding at 1:1: g has 5 guard clauses\n";
    assert_eq!(text(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn a_plugin_that_traps_fails_each_example_with_its_message() {
    let root = project("trapping", TRAPS, &[("traps.yaml", extra_rule("traps", 7))]);
    let output = engine(&["test-rules", "rules"], &root);
    let lines: Vec<String> = text(&output.stdout).lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 7, "{lines:?}");
    for (at, line) in lines.iter().enumerate() {
        let start = format!("rules/traps.yaml: traps: invalid example {}: the rule cannot run on it (!custom/traps): the plugin stopped: ", at + 1);
        assert!(line.starts_with(&start) && line.contains("unreachable"), "{line}");
    }
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn check_rules_names_each_plugin_and_its_interface_version() {
    let root = project("listing", "", &[("guards.yaml", guard_rule(&["function f() {}"], &[GUARDS]))]);
    let output = engine(&["check-rules", "rules"], &root);
    let shown = "rules/guards.yaml: max-guard-clauses: plugin plugins/max-guard-clauses.wasm, interface 1.0.0\n";
    assert_eq!(text(&output.stderr), format!("{shown}1 rules in 1 files, no problems\n"));
    let output = engine(&["check-rules", "--json", "rules"], &root);
    let rules: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(rules[0]["plugin"], "plugins/max-guard-clauses.wasm");
    assert_eq!(rules[0]["interface"], "1.0.0");
}

#[test]
fn check_rules_reports_a_plugin_without_a_check_export() {
    let root = project("no-check", NO_CHECK, &[("none.yaml", extra_rule("none", 1))]);
    let output = engine(&["check-rules", "rules"], &root);
    let expected = "rules/none.yaml:6:9: the plugin rules/../plugins/extra.wasm cannot run: it does not export nitpicker:rule/rule@1.0.0#check\n";
    assert_eq!(text(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn the_plugin_view_prints_handles_spans_fields_and_attributes() {
    let folder = Path::new(FIXTURES).join("custom-rules/tree");
    for (file, language) in [("sample.tsx", "typescript"), ("Sample.java", "java")] {
        let output = engine(&["tree", "--language", language, "--plugin-view", file], &folder);
        let expected = std::fs::read_to_string(folder.join(format!("{file}.plugin.txt"))).expect("expected");
        assert_eq!(text(&output.stdout), expected);
        assert_eq!(output.status.code(), Some(0));
    }
}
