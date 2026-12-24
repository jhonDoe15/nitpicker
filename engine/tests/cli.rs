//! The command line explains itself: argument errors are a message and exit 2, never a panic, and `--help` and
//! `--version` answer.
use std::process::{Command, Output};

fn engine(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(args).current_dir(env!("CARGO_MANIFEST_DIR")).output().expect("engine runs")
}

fn refused(args: &[&str]) -> String {
    let output = engine(args);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
    assert!(stderr.starts_with("nitpicker-engine: "), "{args:?}: {stderr}");
    assert!(!stderr.contains("panicked"), "{args:?}: {stderr}");
    stderr
}

#[test]
fn argument_errors_are_a_message_and_exit_2() {
    assert!(refused(&["typescript-lint", "--bogus"]).contains("unknown argument --bogus"));
    assert!(refused(&["typescript-lint", "--files", "nope.txt"]).contains("cannot read nope.txt"));
    assert!(refused(&["typescript-lint", "--files"]).contains("--files needs a value"));
    assert!(refused(&["typescript-structure"]).contains("--files is required"));
    assert!(refused(&["typescript-reuse", "--files", "nope.txt"]).contains("cannot read"));
    assert!(refused(&["typescript-typed", "--project", "x"]).contains("--compiler is required"));
    assert!(refused(&["near-duplicate-search", "--in"]).contains("--in needs a value"));
    assert!(refused(&["logic-decide", "--in"]).contains("--in needs a value"));
    assert!(refused(&["logic-decide", "--in", "x"]).contains("--out is required"));
    assert!(refused(&["typescript-gather-sources", "--out", "x"]).contains("--request is required"));
    assert!(refused(&["typescript-knip-plugins", "--production"]).contains("--dir is required"));
    assert!(refused(&["typescript-knip-unused-files", "--production"]).contains("--dir is required"));
    assert!(refused(&["typescript-knip-unused-exports", "--config"]).contains("--config needs a value"));
    assert!(refused(&["typescript-knip-dependencies", "--config", "x"]).contains("cannot read x"));
    assert!(refused(&["typescript-knip-report", "--dir", ".", "--config", "x"]).contains("cannot read x"));
    assert!(refused(&["cpd", "--tokens", "many", "--report", "x"]).contains("--tokens needs a number"));
    assert!(refused(&["java-structure", "--structure", "a"]).contains("--classes is required"));
    assert!(refused(&["java-design-facts", "--out", "a"]).contains("--project is required"));
    assert!(refused(&["spring-arch", "--roles"]).contains("--roles needs a value"));
    assert!(refused(&["tree", "--language", "cobol", "x.ts"]).contains("unknown language cobol"));
    assert!(refused(&["java", "--duplicates"]).contains("--duplicates needs a value"));
    assert!(refused(&["java", "--bogus", "src"]).contains("unknown argument --bogus"));
    assert!(refused(&["no-such-folder/x"]).contains("does not exist"));
    assert!(refused(&["typescript-lnit"]).contains("unknown command typescript-lnit"));
}

#[test]
fn help_lists_the_commands_flags_and_exit_statuses() {
    let output = engine(&["--help"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    for expected in ["typescript-lint", "check-rules", "Exit status:", "  2    usage or input error"] {
        assert!(text.contains(expected), "{expected} missing from:\n{text}");
    }
    let output = engine(&["typescript-lint", "--help"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(text.contains("--custom-rules <path>") && text.contains("Exit status:"), "{text}");
    assert_eq!(String::from_utf8_lossy(&engine(&["help", "cpd"]).stdout), String::from_utf8_lossy(&engine(&["cpd", "--help"]).stdout));
}

#[test]
fn version_prints_the_crate_version() {
    let output = engine(&["--version"]);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), format!("nitpicker-engine {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn run_settings_come_from_flags_a_run_file_or_deprecated_variables() {
    let scratch = std::env::temp_dir().join(format!("nitpicker-engine-cli-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("scratch");
    let source = scratch.join("a.ts");
    std::fs::write(&source, "let a = 1;\n").expect("source");
    let run = scratch.join("run.json");
    std::fs::write(&run, r#"{"language": "typescript", "debug": "trace"}"#).expect("run file");
    let from_file = engine(&["tree", "--run", run.to_str().expect("path"), source.to_str().expect("path")]);
    assert!(from_file.status.success(), "{}", String::from_utf8_lossy(&from_file.stderr));
    assert!(String::from_utf8_lossy(&from_file.stdout).contains("VariableDeclaration"));
    std::fs::write(&run, r#"{"no-such-flag": true}"#).expect("run file");
    assert!(refused(&["tree", "--run", run.to_str().expect("path"), source.to_str().expect("path")]).contains("unknown argument --no-such-flag"));
    std::fs::write(&run, r#"{"language": {"nested": 1}}"#).expect("run file");
    assert!(refused(&["tree", "--run", run.to_str().expect("path")]).contains("language: a value is"));
    std::fs::write(&run, r#"{"jdk": true}"#).expect("run file");
    assert!(refused(&["tree", "--run", run.to_str().expect("path")]).contains("jdk: takes a value, not true"));
    std::fs::write(&run, r#"{"custom-rules": []}"#).expect("run file");
    assert!(refused(&["tree", "--run", run.to_str().expect("path")]).contains("an empty list"));
    assert!(refused(&["tree", "--debug", "nope", "x.ts"]).contains("unknown --debug switch nope"));
    assert!(refused(&["tree", "--slow-files", "soon", "x.ts"]).contains("--slow-files needs a number"));
    let legacy = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(["tree"]).arg(&source).env("NP_SUPPRESS_MARKER", "X").output().expect("engine runs");
    assert!(legacy.status.success());
    assert_eq!(String::from_utf8_lossy(&legacy.stderr), "nitpicker-engine: NP_SUPPRESS_MARKER is deprecated; use --suppress-marker\n");
    let flagged = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(["tree", "--suppress-marker", "Y"]).arg(&source).env("NP_SUPPRESS_MARKER", "X").output().expect("engine runs");
    assert_eq!(String::from_utf8_lossy(&flagged.stderr), "", "a flag wins over the variable, without a note");
    let _ = std::fs::remove_dir_all(&scratch);
}

fn listed(args: &[&str]) -> Vec<serde_json::Value> {
    let output = engine(&[&["list-rules", "--json"], args].concat());
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("a JSON list")
}

fn entry<'a>(entries: &'a [serde_json::Value], id: &str, group: &str) -> &'a serde_json::Value {
    entries.iter().find(|entry| entry["id"] == id && entry["group"] == group).unwrap_or_else(|| panic!("{id} in {group} is not listed"))
}

#[test]
fn list_rules_names_every_rule_with_its_language_group_and_needs() {
    let all = listed(&[]);
    assert_eq!(entry(&all, "NeedBraces", "engine")["language"], "java");
    assert_eq!(entry(&all, "SystemOut", "_ErrorProne")["needs"], serde_json::json!(["classpath"]));
    assert_eq!(entry(&all, "SF_SWITCH_FALLTHROUGH", "_SpotBugs")["language"], "java");
    assert_eq!(entry(&all, "strict-boolean-expressions", "typescript-lint")["needs"], serde_json::json!(["types"]));
    assert_eq!(entry(&all, "public-contracts", "typescript-typed")["language"], "typescript");
    let mut ids: Vec<(String, String)> = all.iter().map(|entry| (entry["id"].to_string(), entry["group"].to_string())).collect();
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count, "an id is listed twice in one group");
    assert!(listed(&["--language", "typescript"]).iter().all(|entry| entry["language"] == "typescript"));
    let custom = listed(&["--language", "java", "--custom-rules", "tests/fixtures/custom-rules/java/rules/kind-synchronized.yaml"]);
    assert_eq!(entry(&custom, "custom/kind-synchronized", "custom")["language"], "java");
    let text = String::from_utf8_lossy(&engine(&["list-rules", "--language", "java"]).stdout).into_owned();
    assert!(text.lines().any(|line| line == "NeedBraces\tjava\tengine\t\tNeed braces."), "{text}");
    assert_eq!(entry(&all, "ArrayEquals", "_ErrorProne")["description"], "Reference equality used to compare arrays.");
    assert_eq!(entry(&all, "no-weak-hash", "typescript-lint")["description"], "Disallow MD5 and SHA-1 hashing.");
    assert!(refused(&["list-rules", "--language", "go"]).contains("--language is java, typescript or rust"));
}

#[test]
fn rules_takes_check_names_and_refuses_names_of_nothing() {
    let scratch = std::env::temp_dir().join(format!("nitpicker-engine-cli-rules-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("scratch");
    std::fs::write(scratch.join("A.java"), "class A {\n  void f(Object a) {\n    System.out.println(a == null);\n    if (a.equals(a)) return;\n  }\n}\n").expect("source");
    let folder = scratch.to_str().expect("path");
    assert!(refused(&[folder, "--rules", "NeedBraces,NoSuchRule"]).contains("unknown rules: NoSuchRule"));
    assert!(refused(&["typescript-lint", "--files", "/dev/null", "--rules", "no-such-rule"]).contains("no-such-rule"));
    assert!(refused(&["typescript-lint", "--files", "/dev/null", "--rules", ","]).contains("--rules names no rule"));
    let rules = |selected: &str| -> Vec<String> {
        let output = engine(&[folder, "--rules", selected]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
        report["findings"].as_array().expect("findings").iter().map(|finding| finding["rule"].as_str().expect("rule").to_string()).collect()
    };
    let whole = rules("_ErrorProne");
    assert!(whole.iter().any(|rule| rule == "SystemOut") && whole.iter().any(|rule| rule != "SystemOut"), "{whole:?}");
    assert_eq!(rules("SystemOut"), vec!["SystemOut"]);
    assert_eq!(rules("SystemOut,NeedBraces"), vec!["SystemOut", "NeedBraces"]);
    let _ = std::fs::remove_dir_all(&scratch);
}
