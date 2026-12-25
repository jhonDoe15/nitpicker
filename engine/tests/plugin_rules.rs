//! Rule files with a `plugin:` key run their WebAssembly plugin in the file passes: `typescript-lint` and the
//! Java run. The plugin is offered only the nodes the rule's match accepts, its reports become `custom/<id>`
//! findings, and a plugin that traps, runs out of fuel or memory, or cannot load gives one row or problem, never a
//! crash and never a silent skip.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/plugins");

/// A fresh folder for one test, with the files given.
fn project(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("plugin-rules-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, bytes) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, bytes).expect("write");
    }
    root
}

fn wasm(text: &str) -> Vec<u8> {
    wat::parse_str(text).expect("wat")
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/{name}")).expect("fixture")
}

/// A module whose check runs `body` (which may use `$node`) and then reports the offered node, no captures.
fn reporting(imports: &str, body: &str) -> Vec<u8> {
    wasm(&format!(
        r#"(module
  {imports}
  (memory (export "memory") 1)
  (data (i32.const 256) "app.Shape")
  (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
  (func (export "nitpicker:rule/rule@1.0.0#check") (param $node i32) (result i32)
    {body}
    (i32.store (i32.const 0) (i32.const 0))
    (i32.store (i32.const 4) (i32.const 16))
    (i32.store (i32.const 8) (i32.const 1))
    (i32.store (i32.const 16) (local.get $node))
    (i32.store (i32.const 20) (i32.const 4))
    (i32.store (i32.const 24) (i32.const 0))
    (i32.const 0)))"#
    ))
}

fn rule(id: &str, language: &str, kind: &str, message: &str) -> String {
    format!(
        "id: {id}\nlanguage: {language}\nmessage: \"{message}\"\nmatch:\n  kind: {kind}\nplugin: ../plugins/{id}.wasm\n"
    )
}

fn lint(root: &Path, files: &[&str], ids: &[&str]) -> Output {
    let list: String = files
        .iter()
        .map(|file| format!("{}\t{file}\n", root.join(file).display()))
        .collect();
    std::fs::write(root.join("files.tsv"), list).expect("list");
    let ids: Vec<String> = ids.iter().map(|id| format!("custom/{id}")).collect();
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--rules",
            &ids.join(","),
            "--custom-rules",
            "rules",
            "--files",
            "files.tsv",
        ])
        .current_dir(root)
        .output()
        .expect("engine")
}

fn java(root: &Path, ids: &[&str]) -> Output {
    let ids: Vec<String> = ids.iter().map(|id| format!("custom/{id}")).collect();
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["src", "--custom-rules", "rules", "--rules", &ids.join(",")])
        .current_dir(root)
        .output()
        .expect("engine")
}

fn rows(output: &Output) -> Vec<String> {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    let rows = report["findings"].as_array().expect("findings").iter().map(|found| {
        let text = |key: &str| found[key].as_str().unwrap_or_default().to_string();
        format!(
            "{}:{}:{} {} {}",
            text("file"),
            found["line"],
            found["column"],
            text("rule"),
            text("message")
        )
    });
    let mut rows: Vec<String> = rows.collect();
    rows.sort();
    rows
}

#[test]
fn a_typescript_plugin_rule_reports_with_the_captures_of_the_plugin() {
    let rule = rule(
        "max-guard-clauses",
        "typescript",
        "FunctionDeclaration",
        "$NAME has $COUNT early returns",
    );
    let root = project(
        "guards",
        &[
            ("rules/guards.yaml", rule.as_bytes()),
            ("plugins/max-guard-clauses.wasm", &fixture("max-guard-clauses.wasm")),
            ("src/guards.ts", &fixture("guards.ts")),
        ],
    );
    let found = rows(&lint(&root, &["src/guards.ts"], &["max-guard-clauses"]));
    assert_eq!(
        found,
        vec!["src/guards.ts:3:8 custom/max-guard-clauses route has 5 early returns"]
    );
}

#[test]
fn the_plugin_is_offered_only_what_the_match_accepts() {
    let rule = "id: every\nlanguage: typescript\nmessage: \"offered $SELF\"\nmatch:\n  pattern: \"if ($SELF) return 1;\"\nplugin: ../plugins/every.wasm\n";
    let code = "if (a) return 1;\nif (b) return 2;\nwhile (c) {}\n";
    let root = project(
        "kinds",
        &[
            ("rules/every.yaml", rule.as_bytes()),
            ("plugins/every.wasm", &reporting("", "")),
            ("src/a.ts", code.as_bytes()),
        ],
    );
    assert_eq!(
        rows(&lint(&root, &["src/a.ts"], &["every"])),
        vec!["src/a.ts:1:1 custom/every offered a"]
    );
}

#[test]
fn a_java_plugin_rule_gets_type_answers_from_the_project() {
    let subtype =
        r#"(import "nitpicker:rule/java@1.0.0" "subtype-of" (func $subtype (param i32 i32 i32) (result i32)))"#;
    let check = r#"(if (call $subtype (local.get $node) (i32.const 256) (i32.const 9)) (then
      (i32.store (i32.const 0) (i32.const 0)) (i32.store (i32.const 8) (i32.const 0)) (return (i32.const 0))))"#;
    let rule = rule("shapes", "java", "ClassDeclaration", "a shape");
    let root = project(
        "java-types",
        &[
            ("rules/shapes.yaml", rule.as_bytes()),
            ("plugins/shapes.wasm", &reporting(subtype, check)),
            ("src/app/Shape.java", b"package app;\npublic class Shape {}\n"),
            (
                "src/app/Circle.java",
                b"package app;\npublic class Circle extends Shape {}\n",
            ),
            ("src/app/Other.java", b"package app;\npublic class Other {}\n"),
        ],
    );
    let found = rows(&java(&root, &["shapes"]));
    assert_eq!(
        found,
        vec![
            "src/app/Circle.java:2:8 custom/shapes a shape",
            "src/app/Shape.java:2:8 custom/shapes a shape"
        ]
    );
}

fn stops_with(name: &str, globals: &str, body: &str) -> Vec<String> {
    let rule = rule(name, "typescript", "IfStatement", "found");
    let plugin = reporting(globals, body);
    let root = project(
        name,
        &[
            (&format!("rules/{name}.yaml"), rule.as_bytes()),
            (&format!("plugins/{name}.wasm"), &plugin),
            ("src/a.ts", b"if (a) {}\nif (b) {}\n"),
            ("src/b.ts", b"if (c) {}\n"),
        ],
    );
    rows(&lint(&root, &["src/a.ts", "src/b.ts"], &[name]))
}

fn stops(name: &str, body: &str) -> Vec<String> {
    stops_with(name, "", body)
}

#[test]
fn a_trap_gives_one_row_for_the_file_and_takes_back_its_findings_there() {
    let second = "(global $calls (mut i32) (i32.const 0))";
    let trap = "(global.set $calls (i32.add (global.get $calls) (i32.const 1))) (if (i32.eq (global.get $calls) (i32.const 2)) (then unreachable))";
    let found = stops_with("traps", second, trap);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].starts_with("src/a.ts:0:1 !custom/traps the plugin stopped: "),
        "{found:?}"
    );
    assert_eq!(found[1], "src/b.ts:1:1 custom/traps found");
}

#[test]
fn a_plugin_that_never_returns_runs_out_of_fuel() {
    let found = stops("loops", "(loop $forever (br $forever))");
    assert_eq!(
        found,
        vec![
            "src/a.ts:0:1 !custom/loops the plugin stopped: it ran out of fuel on one node (100000000 units)",
            "src/b.ts:0:1 !custom/loops the plugin stopped: it ran out of fuel on one node (100000000 units)",
        ]
    );
}

#[test]
fn host_calls_burn_fuel_too() {
    let kind = r#"(import "nitpicker:rule/tree@1.0.0" "kind" (func $kind (param i32) (result i32)))"#;
    let rule = rule("calls", "typescript", "IfStatement", "found");
    let plugin = reporting(
        kind,
        "(loop $forever (drop (call $kind (local.get $node))) (br $forever))",
    );
    let root = project(
        "calls",
        &[
            ("rules/calls.yaml", rule.as_bytes()),
            ("plugins/calls.wasm", &plugin),
            ("src/a.ts", b"if (a) {}\n"),
        ],
    );
    let found = rows(&lint(&root, &["src/a.ts"], &["calls"]));
    assert_eq!(
        found,
        vec!["src/a.ts:0:1 !custom/calls the plugin stopped: it ran out of fuel on one node (100000000 units)"]
    );
}

#[test]
fn memory_beyond_the_cap_is_refused() {
    let found = stops(
        "grows",
        "(if (i32.eq (memory.grow (i32.const 2000)) (i32.const -1)) (then unreachable))",
    );
    assert!(
        found
            .iter()
            .all(|row| row.contains("!custom/grows the plugin stopped:")),
        "{found:?}"
    );
    let rule = rule("huge", "java", "ClassDeclaration", "found");
    let huge = wasm(
        r#"(module (memory (export "memory") 2000)
      (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
      (func (export "nitpicker:rule/rule@1.0.0#check") (param i32) (result i32) (i32.const 0)))"#,
    );
    let root = project(
        "huge",
        &[
            ("rules/huge.yaml", rule.as_bytes()),
            ("plugins/huge.wasm", &huge),
            ("src/A.java", b"class A {}\n"),
        ],
    );
    let found = rows(&java(&root, &["huge"]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("src/A.java:0:0 !custom/huge the plugin did not start: "),
        "{found:?}"
    );
}

fn problems(name: &str, rule: &str, plugin: Option<&[u8]>) -> String {
    let mut files: Vec<(&str, &[u8])> = vec![("rules/rule.yaml", rule.as_bytes())];
    if let Some(plugin) = plugin {
        files.push(("rules/p.wasm", plugin));
    }
    let root = project(name, &files);
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["check-rules", "rules"])
        .current_dir(&root)
        .output()
        .expect("engine");
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

const HEAD: &str = "id: p\nlanguage: typescript\nmessage: \"$COUNT returns\"\n";

#[test]
fn check_rules_names_plugin_problems_at_the_plugin_key() {
    let missing = problems(
        "missing",
        &format!("{HEAD}match:\n  kind: IfStatement\nplugin: ./none.wasm\n"),
        None,
    );
    assert!(
        missing.starts_with("rules/rule.yaml:6:9: cannot read the plugin rules/./none.wasm: "),
        "{missing}"
    );
    let newer = wasm(
        r#"(module (memory (export "memory") 1)
      (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
      (func (export "nitpicker:rule/rule@2.0.0#check") (param i32) (result i32) (i32.const 0)))"#,
    );
    let version = problems(
        "version",
        &format!("{HEAD}match:\n  kind: IfStatement\nplugin: p.wasm\n"),
        Some(&newer),
    );
    assert_eq!(
        version,
        "rules/rule.yaml:6:9: the plugin rules/p.wasm cannot run: it is built for interface 2.0, and this engine has interface 1.1\n"
    );
    let text = problems(
        "text",
        &format!("{HEAD}match:\n  kind: IfStatement\nplugin: p.wasm\n"),
        Some(b"not wasm"),
    );
    assert!(
        text.starts_with("rules/rule.yaml:6:9: the plugin rules/p.wasm cannot run: not a WebAssembly module"),
        "{text}"
    );
}

#[test]
fn a_plugin_rule_needs_kinds_and_no_report() {
    let anywhere = problems(
        "anywhere",
        &format!("{HEAD}match:\n  regex: x\nplugin: p.wasm\n"),
        Some(&reporting("", "")),
    );
    assert_eq!(
        anywhere,
        "rules/rule.yaml:6:9: a plugin rule's `match` names the kinds of node the plugin is offered, with `kind` or a pattern\n"
    );
    let report = problems(
        "report",
        &format!("{HEAD}match:\n  pattern: \"f($A)\"\nreport: $A\nplugin: p.wasm\n"),
        Some(&reporting("", "")),
    );
    assert_eq!(
        report,
        "rules/rule.yaml:6:9: a plugin rule reports the nodes its plugin names, so it has no `report`\n"
    );
}

#[test]
fn a_plugin_that_keeps_stopping_is_no_longer_started() {
    let rule = rule("always", "typescript", "IfStatement", "found");
    let mut files: Vec<(String, Vec<u8>)> = vec![
        ("rules/always.yaml".into(), rule.into_bytes()),
        ("plugins/always.wasm".into(), reporting("", "unreachable")),
    ];
    let names: Vec<String> = (0..12).map(|index| format!("src/f{index:02}.ts")).collect();
    files.extend(names.iter().map(|name| (name.clone(), b"if (a) {}\n".to_vec())));
    let borrowed: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let root = project("always", &borrowed);
    let found = rows(&lint(
        &root,
        &names.iter().map(String::as_str).collect::<Vec<_>>(),
        &["always"],
    ));
    assert_eq!(found.len(), 12, "{found:?}");
    assert!(
        found.iter().all(|row| row.contains(" !custom/always the plugin ")),
        "{found:?}"
    );
    let skipped = found
        .iter()
        .filter(|row| row.ends_with("the plugin was not run: it stopped on 5 other files of this run"))
        .count();
    assert!(skipped >= 1 && skipped <= 7, "{found:?}");
}

#[test]
fn state_does_not_carry_from_one_file_to_the_next() {
    let counter = "(global $calls (mut i32) (i32.const 0))";
    let second = "(global.set $calls (i32.add (global.get $calls) (i32.const 1))) (if (i32.ne (global.get $calls) (i32.const 1)) (then unreachable))";
    let rule = rule("once", "typescript", "IfStatement", "found");
    let root = project(
        "once",
        &[
            ("rules/once.yaml", rule.as_bytes()),
            ("plugins/once.wasm", &reporting(counter, second)),
            ("src/a.ts", b"if (a) {}\n"),
            ("src/b.ts", b"if (b) {}\n"),
            ("src/c.ts", b"if (c) {}\n"),
        ],
    );
    let found = rows(&lint(&root, &["src/a.ts", "src/b.ts", "src/c.ts"], &["once"]));
    assert_eq!(
        found,
        vec![
            "src/a.ts:1:1 custom/once found",
            "src/b.ts:1:1 custom/once found",
            "src/c.ts:1:1 custom/once found"
        ]
    );
}

#[test]
fn empty_captures_still_count_against_the_capture_limit() {
    let empty_pairs = wasm(
        r#"(module
  (memory (export "memory") 32)
  (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
  (func (export "nitpicker:rule/rule@1.0.0#check") (param $node i32) (result i32)
    (i32.store (i32.const 4) (i32.const 16))
    (i32.store (i32.const 8) (i32.const 1))
    (i32.store (i32.const 16) (local.get $node))
    (i32.store (i32.const 20) (i32.const 4096))
    (i32.store (i32.const 24) (i32.const 70000))
    (i32.const 0)))"#,
    );
    let rule = rule("pairs", "typescript", "IfStatement", "found");
    let root = project(
        "pairs",
        &[
            ("rules/pairs.yaml", rule.as_bytes()),
            ("plugins/pairs.wasm", &empty_pairs),
            ("src/a.ts", b"if (a) {}\n"),
        ],
    );
    let found = rows(&lint(&root, &["src/a.ts"], &["pairs"]));
    assert_eq!(
        found,
        vec!["src/a.ts:0:1 !custom/pairs the plugin stopped: more than 1048576 bytes of captures from one call"]
    );
}

#[test]
fn an_absolute_plugin_path_is_a_problem() {
    let problem = problems(
        "absolute",
        &format!("{HEAD}match:\n  kind: IfStatement\nplugin: /tmp/p.wasm\n"),
        None,
    );
    assert_eq!(
        problem,
        "rules/rule.yaml:6:9: the plugin path `/tmp/p.wasm` is absolute; write it relative to the rule file\n"
    );
}

/// Fails the check unless the instance looks new: its global, memory, table and name numbers as a new instance
/// has them, and its memory as large. Then changes all of them, as a plugin keeping state would.
const LOOKS_NEW: &str = r#"(module
  (import "nitpicker:rule/tree@1.0.0" "name-of" (func $name_of (param i32 i32) (result i32)))
  (import "nitpicker:rule/source@1.0.0" "path" (func $path (param i32)))
  (memory (export "memory") 1)
  (global $calls (mut i32) (i32.const 0))
  (table $table 1 funcref)
  (elem (i32.const 0) $kept)
  (func $kept)
  (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
  (func (export "nitpicker:rule/rule@1.0.0#check") (param $node i32) (result i32)
    (if (i32.or (global.get $calls) (i32.load (i32.const 512))) (then unreachable))
    (if (ref.is_null (table.get $table (i32.const 0))) (then unreachable))
    (if (i32.ne (memory.size) (i32.const 1)) (then unreachable))
    (call $path (i32.const 32))
    (if (call $name_of (i32.load (i32.const 32)) (i32.load (i32.const 36))) (then unreachable))
    (global.set $calls (i32.const 1))
    (i32.store (i32.const 512) (i32.const 1))
    (table.set $table (i32.const 0) (ref.null func))
    (drop (memory.grow (i32.const 1)))
    (i32.store (i32.const 0) (i32.const 0))
    (i32.store (i32.const 4) (i32.const 16))
    (i32.store (i32.const 8) (i32.const 1))
    (i32.store (i32.const 16) (local.get $node))
    (i32.store (i32.const 20) (i32.const 4))
    (i32.store (i32.const 24) (i32.const 0))
    (i32.const 0)))"#;

/// Runs a plugin that fails unless it looks new over six files, on one thread and on four.
fn looks_new_on_every_file(id: &str, plugin: &str) {
    let names: Vec<String> = (0..6).map(|index| format!("src/f{index}.ts")).collect();
    let mut files: Vec<(String, Vec<u8>)> = vec![
        (
            format!("rules/{id}.yaml"),
            rule(id, "typescript", "IfStatement", "found").into_bytes(),
        ),
        (format!("plugins/{id}.wasm"), wasm(plugin)),
    ];
    files.extend(names.iter().map(|name| (name.clone(), b"if (a) {}\n".to_vec())));
    let borrowed: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let root = project(id, &borrowed);
    let list: String = names
        .iter()
        .map(|file| format!("{}\t{file}\n", root.join(file).display()))
        .collect();
    std::fs::write(root.join("files.tsv"), list).expect("list");
    let expected: Vec<String> = names
        .iter()
        .map(|name| format!("{name}:1:1 custom/{id} found"))
        .collect();
    for threads in ["1", "4"] {
        let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args([
                "typescript-lint",
                "--rules",
                &format!("custom/{id}"),
                "--custom-rules",
                "rules",
                "--files",
                "files.tsv",
            ])
            .env("RAYON_NUM_THREADS", threads)
            .current_dir(&root)
            .output()
            .expect("engine");
        assert_eq!(rows(&output), expected, "{threads} threads");
    }
}

#[test]
fn every_file_gets_the_plugin_as_a_new_instance_has_it() {
    looks_new_on_every_file("new", LOOKS_NEW);
}
