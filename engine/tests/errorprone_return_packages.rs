//! CheckReturnValue checks the packages `--checkreturnvalue-packages` names, as Error Prone checks the packages of
//! `-XepOpt:CheckReturnValue:Packages`. A test source set gets the packages of its own classes and of the main
//! output, so a call into a main package its own sources do not declare is checked; an empty list checks no package.
use std::path::Path;
use std::process::Command;

const LIBRARY: &str = "package lib;

public final class Text {
  public static String trimmed(String text) {
    return text.trim();
  }
}
";

const USES: &str = "package app;

class UsesText {
  String own() {
    return \"\";
  }

  void run() {
    lib.Text.trimmed(\" a \");
    own();
  }
}
";

fn lines(packages: Option<&str>) -> Vec<u64> {
    let tag = packages.map_or("none".to_string(), |listed| format!("[{listed}]"));
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-return-packages-{}-{tag}", std::process::id()));
    let (library, classes, sources) = (dir.join("library"), dir.join("classes"), dir.join("sources"));
    for folder in [&library, &classes, &sources] {
        std::fs::create_dir_all(folder).expect("folder");
    }
    std::fs::write(library.join("Text.java"), LIBRARY).expect("library");
    std::fs::write(sources.join("UsesText.java"), USES).expect("uses");
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    let compiled = Command::new(javac)
        .arg("-d")
        .arg(&classes)
        .arg(library.join("Text.java"))
        .env_remove("JAVA_TOOL_OPTIONS")
        .status()
        .expect("javac runs");
    assert!(compiled.success());
    let out = dir.join("out.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg(&sources)
        .args(["--rules", "_ErrorProne", "--classpath"])
        .arg(&classes)
        .arg("--out")
        .arg(&out);
    command.args(["--errorprone-only", "CheckReturnValue"]);
    if let Some(listed) = packages {
        command.args(["--checkreturnvalue-packages", listed]);
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let findings = report["findings"].as_array().expect("findings").iter();
    let mut found: Vec<u64> = findings
        .filter(|row| row["rule"] == "CheckReturnValue")
        .map(|row| row["line"].as_u64().expect("line"))
        .collect();
    found.sort_unstable();
    found
}

#[test]
fn without_the_setting_the_packages_of_the_sources_are_checked() {
    assert_eq!(lines(None), vec![10]);
}

#[test]
fn the_listed_packages_are_checked_whether_or_not_a_source_declares_them() {
    assert_eq!(lines(Some("lib")), vec![9]);
    assert_eq!(lines(Some("app,lib")), vec![9, 10]);
    assert_eq!(lines(Some("other,lib")), vec![9]);
}

#[test]
fn an_empty_list_checks_no_package() {
    assert_eq!(lines(Some("")), Vec::<u64>::new());
}
