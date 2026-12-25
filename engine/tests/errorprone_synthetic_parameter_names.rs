//! javac reads the parameter names of a class-file method only when the compile passes `-parameters` or runs an
//! annotation processor; otherwise they are `arg0`, `arg1`, ..., whether the class file has a `LocalVariableTable` or a
//! `MethodParameters` attribute. `--synthetic-parameter-names` gives the engine those names, so the name-based checks
//! stay silent on calls into class files as Error Prone does.
use std::path::Path;
use std::process::Command;

const LIBRARY: &str = "package lib;

public final class Range {
  public static void span(int start, int end) {}

  public static void move(String source, String target) {}
}
";

const USES: &str = "package app;

import lib.Range;

class Uses {
  void run(String target, String source) {
    Range.span(1 /* start= */, 2);
    Range.span(/* end= */ 1, /* start= */ 2);
    Range.move(target, source);
  }
}
";

const CHECKS: &str = "ParameterComment,ParameterName,ArgumentSelectionDefectChecker";

fn rows(javac_flag: &str, synthetic: bool) -> Vec<(u64, String)> {
    let tag = format!("{}{javac_flag}-{synthetic}", std::process::id());
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-parameter-names-{tag}"));
    let (library, classes, sources) = (dir.join("library"), dir.join("classes"), dir.join("sources"));
    for folder in [&library, &classes, &sources] {
        std::fs::create_dir_all(folder).expect("folder");
    }
    std::fs::write(library.join("Range.java"), LIBRARY).expect("library");
    std::fs::write(sources.join("Uses.java"), USES).expect("uses");
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    let mut compile = Command::new(javac);
    compile
        .arg(javac_flag)
        .arg("-d")
        .arg(&classes)
        .arg(library.join("Range.java"))
        .env_remove("JAVA_TOOL_OPTIONS");
    assert!(compile.status().expect("javac runs").success());
    let out = dir.join("out.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg(&sources)
        .args(["--rules", "_ErrorProne", "--classpath"])
        .arg(&classes)
        .arg("--out")
        .arg(&out);
    command.args(["--errorprone-only", CHECKS]);
    if synthetic {
        command.arg("--synthetic-parameter-names");
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let findings = report["findings"].as_array().expect("findings").iter();
    let mut found: Vec<(u64, String)> = findings
        .map(|row| {
            (
                row["line"].as_u64().expect("line"),
                row["rule"].as_str().expect("rule").to_string(),
            )
        })
        .collect();
    found.sort();
    found
}

fn named() -> Vec<(u64, String)> {
    [
        (7, "ParameterComment"),
        (8, "ParameterName"),
        (8, "ParameterName"),
        (9, "ArgumentSelectionDefectChecker"),
    ]
    .iter()
    .map(|(line, rule)| (*line, (*rule).to_string()))
    .collect()
}

#[test]
fn without_the_setting_class_file_names_are_read() {
    assert_eq!(rows("-g", false), named());
    assert_eq!(rows("-parameters", false), named());
}

#[test]
fn with_the_setting_class_file_parameters_are_synthetic() {
    assert_eq!(rows("-g", true), Vec::new());
    assert_eq!(rows("-parameters", true), Vec::new());
}
