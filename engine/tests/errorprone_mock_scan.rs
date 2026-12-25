use std::path::PathBuf;
use std::process::Command;

fn report(case: &str, files: &[(&str, &str)], flags: &[&str]) -> serde_json::Value {
    let root: PathBuf = std::env::temp_dir().join(format!("nitpicker-ep-mock-scan-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (name, source) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, source).expect("write");
    }
    let out = root.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(["--errorprone-only", "DirectInvocationOnMock"])
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    report
}

const MOCK: &str = "package org.mockito; public @interface Mock {}";

const BASE: &str = "package e;

import org.mockito.Mock;

class Base {
  @Mock Service inherited;
}
";

const INHERITING: &str = "package e;

class ServiceTest extends Base {
  static class Real {
    int value() { return 0; }
  }

  void a(Real real) {
    real.value();
    inherited.value();
  }
}
";

#[test]
fn a_mock_field_of_a_base_class_in_another_file_is_seen() {
    let files = [
        ("org/mockito/Mock.java", MOCK),
        (
            "e/Service.java",
            "package e; class Service { int value() { return 0; } }",
        ),
        ("e/Base.java", BASE),
        ("e/ServiceTest.java", INHERITING),
    ];
    let found = report("inherited", &files, &[]);
    let lines: Vec<_> = found["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "DirectInvocationOnMock")
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    assert_eq!(lines, vec![10]);
}

#[test]
fn a_file_without_mocks_is_still_handed_back_for_an_unknown_generated_marker() {
    let files = [
        ("x/Generated.java", "package x; public @interface Generated {}"),
        (
            "e/T.java",
            "package e; import x.Generated; class T { @Generated void a() { String.valueOf(1); } }",
        ),
    ];
    let found = report("generated", &files, &["--errorprone-quiet-generated", ""]);
    let handed = found["handBacks"].to_string();
    assert!(
        handed.contains("T.java") && handed.contains("DirectInvocationOnMock"),
        "{handed}"
    );
}
