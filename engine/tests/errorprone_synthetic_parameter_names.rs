//! javac reads the parameter names of a class-file method only when the compile passes `-parameters` or runs an
//! annotation processor; otherwise they are `arg0`, `arg1`, ..., whether the class file has a `LocalVariableTable` or a
//! `MethodParameters` attribute. `--synthetic-parameter-names` gives the engine those names, so the name-based checks
//! stay silent on calls into class files as Error Prone does.
use std::path::{Path, PathBuf};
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

/// The arguments of the engine's call, which writes `out`.
fn arguments(dir: &Path, out: &Path, synthetic: bool) -> Vec<String> {
    let text = |path: &Path| path.display().to_string();
    let mut arguments = vec![text(&dir.join("sources"))];
    arguments.extend(["--rules", "_ErrorProne", "--errorprone-only", CHECKS, "--classpath"].map(String::from));
    arguments.extend([text(&dir.join("classes")), "--out".to_string(), text(out)]);
    if synthetic {
        arguments.push("--synthetic-parameter-names".to_string());
    }
    arguments
}

/// A folder with the compiled library and the sources that use it.
fn project(tag: &str, javac_flag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-parameter-names-{}-{tag}", std::process::id()));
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
    dir
}

fn found(out: &Path) -> Vec<(u64, String)> {
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out).expect("report")).expect("json");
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

fn rows(javac_flag: &str, synthetic: bool) -> Vec<(u64, String)> {
    let dir = project(&format!("{javac_flag}-{synthetic}"), javac_flag);
    let out = dir.join("out.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(arguments(&dir, &out, synthetic));
    assert!(command.status().expect("engine runs").success());
    let found = found(&out);
    let _ = std::fs::remove_dir_all(&dir);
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

#[test]
fn the_families_of_one_process_each_have_their_own_names() {
    let dir = project("module", "-g");
    for order in [[false, true, false], [true, false, true]] {
        let outs: Vec<PathBuf> = (0..order.len()).map(|at| dir.join(format!("{at}.json"))).collect();
        let families: Vec<serde_json::Value> = order
            .iter()
            .zip(&outs)
            .map(|(synthetic, out)| {
                let name = out.display().to_string();
                serde_json::json!({ "name": name, "command": "java", "arguments": arguments(&dir, out, *synthetic) })
            })
            .collect();
        let (request, hand_back) = (dir.join("request.json"), dir.join("hand-back.json"));
        let written = serde_json::json!({ "handBack": hand_back.display().to_string(), "families": families });
        std::fs::write(&request, written.to_string()).expect("request");
        let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
        let status = command.arg("java-module").arg(&request).status().expect("engine runs");
        assert!(status.success());
        for (synthetic, out) in order.iter().zip(&outs) {
            let expected = if *synthetic { Vec::new() } else { named() };
            assert_eq!(found(out), expected, "{order:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
