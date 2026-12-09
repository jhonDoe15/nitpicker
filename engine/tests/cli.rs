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
    assert!(refused(&["typescript-gather-sources", "--out", "x"]).contains("--request is required"));
    assert!(refused(&["typescript-knip-plugins", "--production"]).contains("--dir is required"));
    assert!(refused(&["cpd", "--tokens", "many", "--report", "x"]).contains("--tokens needs a number"));
    assert!(refused(&["java-structure", "--structure", "a"]).contains("--classes is required"));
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
    assert!(refused(&["tree", "--debug", "nope", "x.ts"]).contains("unknown --debug switch nope"));
    assert!(refused(&["tree", "--slow-files", "soon", "x.ts"]).contains("--slow-files needs a number"));
    let legacy = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(["tree"]).arg(&source).env("NP_SUPPRESS_MARKER", "X").output().expect("engine runs");
    assert!(legacy.status.success());
    assert_eq!(String::from_utf8_lossy(&legacy.stderr), "nitpicker-engine: NP_SUPPRESS_MARKER is deprecated; use --suppress-marker\n");
    let flagged = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(["tree", "--suppress-marker", "Y"]).arg(&source).env("NP_SUPPRESS_MARKER", "X").output().expect("engine runs");
    assert_eq!(String::from_utf8_lossy(&flagged.stderr), "", "a flag wins over the variable, without a note");
    let _ = std::fs::remove_dir_all(&scratch);
}
