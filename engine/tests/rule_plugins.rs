//! A WebAssembly rule plugin built against `wit/rule.wit`, run by a rule file: the Rust plugins in
//! `tests/fixtures/plugins/` (`probe` calls every host function and reports what it got, as `probe.txt` keeps it),
//! and small hand-written modules for Java and for the ways a plugin is refused or stops.
use std::path::PathBuf;
use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/plugins");
const BOTH_METHODS: [&str; 2] = ["Shapes.java:4:9 found", "Shapes.java:9:12 found"];
const METHODS: &str = "  kind: MethodDeclaration\n";

/// A folder with the plugin, a rule named `p` that offers it the nodes `matches` accepts, and the fixture sources.
fn project(name: &str, plugin: &[u8], matches: &str, message: &str, sources: &[&str]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rule-plugins-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).expect("folder");
    let language = if sources.iter().any(|source| source.ends_with(".java")) {
        "java"
    } else {
        "typescript"
    };
    let rule = format!("id: p\nlanguage: {language}\nmessage: \"{message}\"\nmatch:\n{matches}plugin: p.wasm\n");
    std::fs::write(root.join("rule.yaml"), rule).expect("rule");
    std::fs::write(root.join("p.wasm"), plugin).expect("plugin");
    for source in sources {
        std::fs::copy(format!("{FIXTURES}/{source}"), root.join("src").join(source)).expect("source");
    }
    root
}

fn wasm(text: &str) -> Vec<u8> {
    wat::parse_str(text).expect("wat")
}

fn engine(root: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(args)
        .current_dir(root)
        .output()
        .expect("engine")
}

/// The rule's findings on the sources, one `file:line:column message` each.
fn rows(root: &PathBuf, sources: &[&str]) -> Vec<String> {
    let files: String = sources
        .iter()
        .map(|source| format!("{}\t{source}\n", root.join("src").join(source).display()))
        .collect();
    std::fs::write(root.join("files.tsv"), files).expect("list");
    let output = match sources[0].ends_with(".java") {
        true => engine(root, &["src", "--custom-rules", "rule.yaml", "--rules", "custom/p"]),
        false => engine(
            root,
            &[
                "typescript-lint",
                "--custom-rules",
                "rule.yaml",
                "--rules",
                "custom/p",
                "--files",
                "files.tsv",
            ],
        ),
    };
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    let text = |row: &serde_json::Value, key: &str| row[key].as_str().unwrap_or_default().replace("src/", "");
    let findings = report["findings"].as_array().expect("findings");
    findings
        .iter()
        .map(|row| {
            format!(
                "{}:{}:{} {}",
                text(row, "file"),
                row["line"],
                row["column"],
                text(row, "message").escape_debug()
            )
        })
        .collect()
}

/// The rows of a hand-written plugin that is offered the two methods of `Shapes.java`.
fn methods(name: &str, text: &str) -> Vec<String> {
    rows(
        &project(name, &wasm(text), METHODS, "found", &["Shapes.java"]),
        &["Shapes.java"],
    )
}

fn refused(name: &str, text: &str) -> String {
    let output = engine(
        &project(name, &wasm(text), METHODS, "found", &["Shapes.java"]),
        &["check-rules", "rule.yaml"],
    );
    assert_eq!(output.status.code(), Some(2));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The row of a plugin that is read but cannot start on a file.
fn not_started(name: &str, text: &str) -> String {
    let found = methods(name, text);
    assert_eq!(found.len(), 1, "{found:?}");
    found[0]
        .strip_prefix("Shapes.java:0:0 the plugin did not start: ")
        .unwrap_or_else(|| panic!("{found:?}"))
        .to_string()
}

/// A module that answers every offered node with one report on it, no captures, when `test` leaves 1 on the stack.
fn reporting_as(version: &str, imports: &str, test: &str) -> String {
    format!(
        r#"(module
  {imports}
  (memory (export "memory") 1)
  (data (i32.const 256) "java.lang.Deprecated")
  (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
  (func (export "nitpicker:rule/rule@{version}#check") (param $node i32) (result i32)
    (i32.store (i32.const 0) (i32.const 0))
    (i32.store (i32.const 8) (i32.const 0))
    (if ({test}) (then
      (i32.store (i32.const 16) (local.get $node))
      (i32.store (i32.const 20) (i32.const 4))
      (i32.store (i32.const 24) (i32.const 0))
      (i32.store (i32.const 8) (i32.const 1))))
    (i32.store (i32.const 4) (i32.const 16))
    (i32.const 0)))"#
    )
}

fn reporting(imports: &str, test: &str) -> String {
    reporting_as("1.0.0", imports, test)
}

#[test]
fn rust_plugin_reports_functions_with_many_guards() {
    let plugin = std::fs::read(format!("{FIXTURES}/max-guard-clauses.wasm")).expect("plugin");
    let kinds = "  any:\n    - kind: FunctionDeclaration\n    - kind: ArrowFunctionExpression\n";
    let found = rows(
        &project("guards", &plugin, kinds, "$NAME has $COUNT", &["guards.ts"]),
        &["guards.ts"],
    );
    assert_eq!(
        found,
        vec!["guards.ts:3:8 route has 5", "guards.ts:19:22 this function has 5"]
    );
}

#[test]
fn java_plugin_asks_for_annotations() {
    let annotated =
        r#"(import "nitpicker:rule/java@1.0.0" "annotated" (func $annotated (param i32 i32 i32) (result i32)))"#;
    let plugin = reporting(
        annotated,
        "i32.eqz (call $annotated (local.get $node) (i32.const 256) (i32.const 20))",
    );
    assert_eq!(methods("annotated", &plugin), vec!["Shapes.java:9:12 found"]);
}

#[test]
fn every_offered_node_of_the_kinds_is_reported() {
    assert_eq!(methods("all", &reporting("", "i32.const 1")), BOTH_METHODS);
}

#[test]
fn an_initialize_export_runs_before_the_first_check() {
    let initialize =
        r#"(global $ready (mut i32) (i32.const 0)) (func (export "_initialize") (global.set $ready (i32.const 1)))"#;
    assert_eq!(
        methods("initialized", &reporting(initialize, "global.get $ready")),
        BOTH_METHODS
    );
    let trapping = r#"(func (export "_initialize") unreachable)"#;
    assert!(not_started("initialize-traps", &reporting(trapping, "i32.const 1")).contains("its `_initialize` stopped"));
}

#[test]
fn newer_interface_version_is_refused() {
    let newer = r#"(import "nitpicker:rule/tree@2.0.0" "kind" (func (param i32) (result i32)))"#;
    assert!(
        refused("newer", &reporting(newer, "i32.const 1"))
            .contains("it is built for interface 2.0, and this engine has interface 1.1")
    );
}

#[test]
fn probe_sees_every_host_function_answer() {
    let plugin = std::fs::read(format!("{FIXTURES}/probe.wasm")).expect("plugin");
    let names =
        "KIND PLACE TEXT PARENT CHILDREN SIBLINGS IN FIELDS NAME NAMED FILE LINE SELF SEMANTICS DESCENDANTS AGREES";
    let message = names
        .split(' ')
        .map(|name| format!("{}=${name}", name.to_lowercase()))
        .collect::<Vec<_>>()
        .join(" ");
    let probed = |name: &str, matches: &str, source: &str| {
        rows(&project(name, &plugin, matches, &message, &[source]), &[source])
    };
    let mut seen = probed(
        "probe-typescript",
        "  kind: Identifier\n  pattern: $SELF\n",
        "guards.ts",
    );
    seen.extend(probed(
        "probe-java",
        "  any:\n    - kind: MethodDeclaration\n    - kind: Annotation\n",
        "Shapes.java",
    ));
    let seen = seen.join("\n") + "\n";
    assert!(
        seen.matches("agrees=true").count() > 10 && !seen.contains("agrees=false"),
        "{seen}"
    );
    assert_eq!(
        seen,
        std::fs::read_to_string(format!("{FIXTURES}/probe.txt")).expect("probe.txt")
    );
}

#[test]
fn major_version_of_the_export_alone_is_checked() {
    let problem = refused("export-only", &reporting_as("2.0.0", "", "i32.const 1"));
    assert!(
        problem.contains("it is built for interface 2.0, and this engine has interface 1.1"),
        "{problem}"
    );
}

#[test]
fn newer_minor_version_runs_when_it_needs_nothing_new() {
    let minor = r#"(import "nitpicker:rule/tree@1.2.0" "kind" (func (param i32) (result i32)))"#;
    assert_eq!(
        methods("minor", &reporting_as("1.2.0", minor, "i32.const 1")),
        BOTH_METHODS
    );
    let newer = r#"(import "nitpicker:rule/tree@1.2.0" "siblings" (func (param i32) (result i32)))"#;
    let problem = not_started("minor-new", &reporting_as("1.2.0", newer, "i32.const 1"));
    assert!(
        problem.contains(
            "it needs `siblings` of `nitpicker:rule/tree@1.2.0`, which interface 1.1 of this engine does not have"
        ),
        "{problem}"
    );
}

#[test]
fn imports_outside_the_interface_are_refused() {
    let clock = r#"(import "wasi_snapshot_preview1" "clock_time_get" (func (param i32 i64 i32) (result i32)))"#;
    let problem = refused("clock", &reporting(clock, "i32.const 1"));
    assert!(
        problem.contains("it imports `clock_time_get` from `wasi_snapshot_preview1`"),
        "{problem}"
    );
}

#[test]
fn unknown_function_of_a_known_version_is_refused() {
    let unknown = r#"(import "nitpicker:rule/tree@1.0.0" "siblings" (func (param i32) (result i32)))"#;
    let problem = not_started("unknown", &reporting(unknown, "i32.const 1"));
    assert!(
        problem.contains("it needs `siblings` of `nitpicker:rule/tree@1.0.0`"),
        "{problem}"
    );
    let wrong = r#"(import "nitpicker:rule/tree@1.0.0" "kind" (func (param i64) (result i32)))"#;
    let problem = not_started("wrong", &reporting(wrong, "i32.const 1"));
    assert!(
        problem.contains("it imports `kind` of `nitpicker:rule/tree@1.0.0` with another signature"),
        "{problem}"
    );
}

#[test]
fn missing_exports_are_refused() {
    let problem = refused("empty", r#"(module (memory (export "memory") 1))"#);
    assert!(
        problem.contains("it does not export nitpicker:rule/rule@1.1.0#check, cabi_realloc"),
        "{problem}"
    );
    let problem = refused(
        "odd-version",
        &reporting(
            r#"(import "nitpicker:rule/tree@01.0.0" "kind" (func (param i32) (result i32)))"#,
            "i32.const 1",
        ),
    );
    assert!(
        problem.contains("`nitpicker:rule/tree@01.0.0` names no interface version this engine reads"),
        "{problem}"
    );
}

#[test]
fn a_bad_handle_stops_the_plugin_on_that_file() {
    let kind = r#"(import "nitpicker:rule/tree@1.0.0" "kind" (func $kind (param i32) (result i32)))"#;
    let bad = reporting(
        kind,
        "block (result i32) (drop (call $kind (i32.const 99999))) (i32.const 1)",
    );
    let found = methods("bad-handle", &bad);
    assert!(
        found.len() == 1 && found[0].contains("no node 99999 in this file"),
        "{found:?}"
    );
}

#[test]
fn an_error_result_stops_the_plugin_with_its_text() {
    let gave_up = r#"(module
  (memory (export "memory") 1)
  (data (i32.const 64) "type unknown")
  (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
  (func (export "nitpicker:rule/rule@1.0.0#check") (param i32) (result i32)
    (i32.store (i32.const 0) (i32.const 1))
    (i32.store (i32.const 4) (i32.const 64))
    (i32.store (i32.const 8) (i32.const 12))
    (i32.const 0)))"#;
    assert_eq!(
        methods("gave-up", gave_up),
        vec!["Shapes.java:0:0 the plugin stopped: the plugin gave up: type unknown"]
    );
}

#[test]
fn a_report_on_no_node_stops_the_plugin() {
    let found = methods(
        "no-node",
        &reporting("", "i32.const 1").replace("(local.get $node))", "(i32.const 99999))"),
    );
    assert_eq!(
        found,
        vec!["Shapes.java:0:0 the plugin stopped: a report on no node 99999 in this file"]
    );
}

#[test]
fn a_host_call_from_cabi_realloc_stops_the_plugin_instead_of_recursing() {
    let text = r#"(import "nitpicker:rule/tree@1.0.0" "text" (func $text (param i32 i32)))"#;
    let plugin = reporting(text, "block (result i32) (call $text (local.get $node) (i32.const 64)) (i32.const 1)").replace(
        "(func (export \"cabi_realloc\") (param i32 i32 i32 i32) (result i32) (i32.const 1024))",
        "(func (export \"cabi_realloc\") (param i32 i32 i32 i32) (result i32) (call $text (i32.const 0) (i32.const 64)) (i32.const 1024))",
    );
    let found = methods("recursion", &plugin);
    assert!(found[0].contains("cabi_realloc called a host function"), "{found:?}");
}

#[test]
fn too_many_reports_or_capture_bytes_stop_the_plugin() {
    let many = reporting("", "i32.const 1").replace(
        "(i32.store (i32.const 8) (i32.const 1))",
        "(i32.store (i32.const 8) (i32.const 10001))",
    );
    assert!(methods("many", &many)[0].contains("10001 reports from one call, more than 10000"));
    let big = reporting("(memory 0)", "i32.const 1")
        .replace("(memory 0)", "")
        .replace("(memory (export \"memory\") 1)", "(memory (export \"memory\") 32)")
        .replace("(i32.store (i32.const 24) (i32.const 0))", "(i32.store (i32.const 20) (i32.const 32)) (i32.store (i32.const 24) (i32.const 1)) (i32.store (i32.const 36) (i32.const 2000000))");
    assert!(methods("big", &big)[0].contains("more than 1048576 bytes of captures from one call"));
}
