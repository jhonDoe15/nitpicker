//! `run-plugin` runs a WebAssembly rule plugin built against `wit/rule.wit` over files: the Rust plugins in
//! `tests/fixtures/plugins/` (`probe` calls every host function and reports what it got, as `probe.txt` keeps it),
//! and small hand-written modules for Java and for the ways a plugin is refused or stops.
use std::path::PathBuf;
use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/plugins");

fn run_with(plugin: &str, kinds: &str, files: &[&str], more: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(["run-plugin", "--plugin", plugin, "--kind", kinds]).args(more).args(files).current_dir(FIXTURES);
    command.output().expect("engine")
}

fn run(plugin: &str, kinds: &str, file: &str) -> Output {
    run_with(plugin, kinds, &[file], &[])
}

fn module(name: &str, text: &str) -> String {
    let folder = std::env::temp_dir().join(format!("rule-plugins-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let path: PathBuf = folder.join(format!("{name}.wasm"));
    std::fs::write(&path, wat::parse_str(text).expect("wat")).expect("write");
    path.display().to_string()
}

/// A module that answers every offered node with one report on it, no captures, when `test` leaves 1 on the stack.
fn reporting_as(version: &str, imports: &str, test: &str) -> String {
    format!(
        r#"(module
  {imports}
  (memory (export "memory") 1)
  (data (i32.const 256) "Deprecated")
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

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn rust_plugin_reports_functions_with_many_guards() {
    let output = run("max-guard-clauses.wasm", "FunctionDeclaration,ArrowFunctionExpression", "guards.ts");
    assert_eq!(stdout(&output), "guards.ts:3:8: NAME=route COUNT=5\nguards.ts:19:22: NAME=this function COUNT=5\n");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn java_plugin_asks_for_annotations() {
    let annotated = r#"(import "nitpicker:rule/java@1.0.0" "annotated" (func $annotated (param i32 i32 i32) (result i32)))"#;
    let plugin = module("annotated", &reporting(annotated, "i32.eqz (call $annotated (local.get $node) (i32.const 256) (i32.const 10))"));
    let output = run(&plugin, "MethodDeclaration", "Shapes.java");
    assert_eq!(stdout(&output), "Shapes.java:8:5:\n");
}

#[test]
fn every_offered_node_of_the_kinds_is_reported() {
    let plugin = module("all", &reporting("", "i32.const 1"));
    let output = run(&plugin, "MethodDeclaration", "Shapes.java");
    assert_eq!(stdout(&output), "Shapes.java:4:5:\nShapes.java:8:5:\n");
}

#[test]
fn an_initialize_export_runs_before_the_first_check() {
    let initialize = r#"(global $ready (mut i32) (i32.const 0)) (func (export "_initialize") (global.set $ready (i32.const 1)))"#;
    let output = run(&module("initialized", &reporting(initialize, "global.get $ready")), "MethodDeclaration", "Shapes.java");
    assert_eq!(stdout(&output), "Shapes.java:4:5:\nShapes.java:8:5:\n");
    let trapping = r#"(func (export "_initialize") unreachable)"#;
    assert!(refused("initialize-traps", &reporting(trapping, "i32.const 1")).contains("its `_initialize` stopped"));
}

fn refused(name: &str, text: &str) -> String {
    let output = run(&module(name, text), "MethodDeclaration", "Shapes.java");
    assert_eq!(output.status.code(), Some(2));
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn newer_interface_version_is_refused() {
    let newer = r#"(import "nitpicker:rule/tree@2.0.0" "kind" (func (param i32) (result i32)))"#;
    assert!(refused("newer", &reporting(newer, "i32.const 1")).contains("it is built for interface 2.0, and this engine has interface 1.1"));
}

#[test]
fn probe_sees_every_host_function_answer() {
    let typescript = run_with("probe.wasm", "Identifier", &["guards.ts"], &["--capture", "SELF"]);
    let java = run_with("probe.wasm", "MethodDeclaration,Annotation", &["Shapes.java"], &["--capture", "SELF"]);
    let expected = std::fs::read_to_string(format!("{FIXTURES}/probe.txt")).expect("probe.txt");
    let seen = stdout(&typescript) + &stdout(&java);
    assert!(seen.matches("agrees=true").count() > 10 && !seen.contains("agrees=false"), "{seen}");
    assert_eq!(seen, expected);
}

#[test]
fn major_version_of_the_export_alone_is_checked() {
    let problem = refused("export-only", &reporting_as("2.0.0", "", "i32.const 1"));
    assert!(problem.contains("it is built for interface 2.0, and this engine has interface 1.1"), "{problem}");
}

#[test]
fn newer_minor_version_runs_when_it_needs_nothing_new() {
    let minor = r#"(import "nitpicker:rule/tree@1.2.0" "kind" (func (param i32) (result i32)))"#;
    let output = run(&module("minor", &reporting_as("1.2.0", minor, "i32.const 1")), "MethodDeclaration", "Shapes.java");
    assert_eq!(stdout(&output), "Shapes.java:4:5:\nShapes.java:8:5:\n");
    let newer = r#"(import "nitpicker:rule/tree@1.2.0" "siblings" (func (param i32) (result i32)))"#;
    let problem = refused("minor-new", &reporting_as("1.2.0", newer, "i32.const 1"));
    assert!(problem.contains("it needs `siblings` of `nitpicker:rule/tree@1.2.0`, which interface 1.1 of this engine does not have"), "{problem}");
}

#[test]
fn imports_outside_the_interface_are_refused() {
    let clock = r#"(import "wasi_snapshot_preview1" "clock_time_get" (func (param i32 i64 i32) (result i32)))"#;
    let problem = refused("clock", &reporting(clock, "i32.const 1"));
    assert!(problem.contains("it imports `clock_time_get` from `wasi_snapshot_preview1`"), "{problem}");
}

#[test]
fn unknown_function_of_a_known_version_is_refused() {
    let unknown = r#"(import "nitpicker:rule/tree@1.0.0" "siblings" (func (param i32) (result i32)))"#;
    let problem = refused("unknown", &reporting(unknown, "i32.const 1"));
    assert!(problem.contains("it needs `siblings` of `nitpicker:rule/tree@1.0.0`"), "{problem}");
    let wrong = r#"(import "nitpicker:rule/tree@1.0.0" "kind" (func (param i64) (result i32)))"#;
    let problem = refused("wrong", &reporting(wrong, "i32.const 1"));
    assert!(problem.contains("it imports `kind` of `nitpicker:rule/tree@1.0.0` with another signature"), "{problem}");
}

#[test]
fn missing_exports_are_refused() {
    let problem = refused("empty", r#"(module (memory (export "memory") 1))"#);
    assert!(problem.contains("it does not export nitpicker:rule/rule@1.1.0#check, cabi_realloc"), "{problem}");
    let problem = refused("odd-version", &reporting(r#"(import "nitpicker:rule/tree@01.0.0" "kind" (func (param i32) (result i32)))"#, "i32.const 1"));
    assert!(problem.contains("`nitpicker:rule/tree@01.0.0` names no interface version this engine reads"), "{problem}");
}

#[test]
fn a_trap_or_a_bad_handle_stops_the_plugin_on_that_file() {
    let trap = module("trap", &reporting("", "unreachable"));
    let output = run(&trap, "MethodDeclaration", "Shapes.java");
    assert!(stdout(&output).starts_with("Shapes.java:0:0: the plugin stopped: "), "{}", stdout(&output));
    assert_eq!(output.status.code(), Some(0));
    let kind = r#"(import "nitpicker:rule/tree@1.0.0" "kind" (func $kind (param i32) (result i32)))"#;
    let bad = module("bad-handle", &reporting(kind, "block (result i32) (drop (call $kind (i32.const 99999))) (i32.const 1)"));
    let output = run(&bad, "MethodDeclaration", "Shapes.java");
    assert!(stdout(&output).contains("no node 99999 in this file"), "{}", stdout(&output));
}

fn stopped(name: &str, text: &str) -> String {
    let output = run_with(&module(name, text), "MethodDeclaration", &["Shapes.java", "Shapes.java"], &[]);
    assert_eq!(output.status.code(), Some(0));
    stdout(&output)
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
    let lines = stopped("gave-up", gave_up);
    assert_eq!(lines, "Shapes.java:0:0: the plugin stopped: the plugin gave up: type unknown\n".repeat(2));
}

#[test]
fn a_report_on_no_node_stops_the_plugin() {
    let lines = stopped("no-node", &reporting("", "i32.const 1").replace("(local.get $node))", "(i32.const 99999))"));
    assert!(lines.starts_with("Shapes.java:0:0: the plugin stopped: a report on no node 99999 in this file\n"), "{lines}");
}

#[test]
fn a_host_call_from_cabi_realloc_stops_the_plugin_instead_of_recursing() {
    let text = r#"(import "nitpicker:rule/tree@1.0.0" "text" (func $text (param i32 i32)))"#;
    let plugin = reporting(text, "block (result i32) (call $text (local.get $node) (i32.const 64)) (i32.const 1)").replace(
        "(func (export \"cabi_realloc\") (param i32 i32 i32 i32) (result i32) (i32.const 1024))",
        "(func (export \"cabi_realloc\") (param i32 i32 i32 i32) (result i32) (call $text (i32.const 0) (i32.const 64)) (i32.const 1024))",
    );
    let lines = stopped("recursion", &plugin);
    assert!(lines.contains("cabi_realloc called a host function"), "{lines}");
}

#[test]
fn too_many_reports_or_capture_bytes_stop_the_plugin() {
    let many = reporting("", "i32.const 1").replace("(i32.store (i32.const 8) (i32.const 1))", "(i32.store (i32.const 8) (i32.const 10001))");
    assert!(stopped("many", &many).contains("10001 reports from one call, more than 10000"));
    let big = reporting("(memory 0)", "i32.const 1")
        .replace("(memory 0)", "")
        .replace("(memory (export \"memory\") 1)", "(memory (export \"memory\") 32)")
        .replace("(i32.store (i32.const 24) (i32.const 0))", "(i32.store (i32.const 20) (i32.const 32)) (i32.store (i32.const 24) (i32.const 1)) (i32.store (i32.const 36) (i32.const 2000000))");
    assert!(stopped("big", &big).contains("more than 1048576 bytes of captures from one call"));
}

#[test]
fn a_new_instance_follows_a_stop() {
    let counter = r#"(global $calls (mut i32) (i32.const 0))"#;
    let test = "block (result i32) (global.set $calls (i32.add (global.get $calls) (i32.const 1))) (if (i32.eq (global.get $calls) (i32.const 1)) (then unreachable)) (i32.const 1)";
    let lines = stopped("counter", &reporting(counter, test));
    assert_eq!(lines.matches("Shapes.java:0:0: the plugin stopped: ").count(), 2, "{lines}");
}
