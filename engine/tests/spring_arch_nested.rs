//! Rule `spring-test-placement` on nested classes: one without test methods and without `@Nested` is a fixture.
//! `fixtures/spring-arch-nested/classes` holds the classes of `Holders.java` there.
use serde_json::Value;
use std::path::Path;
use std::process::Command;

#[test]
fn only_nested_classes_that_hold_tests_are_reported() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let classes = fixtures.join("spring-arch-classes");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-spring-arch-nested-{}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("spring-arch")
        .arg(&out)
        .arg(classes.join("main"))
        .arg(fixtures.join("spring-arch-nested").join("classes"))
        .arg("--classpath")
        .arg(classes.join("stubs"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut reported: Vec<&str> = report["violations"]
        .as_array()
        .expect("violations")
        .iter()
        .filter(|row| row["rule"] == "spring-test-placement")
        .map(|row| row["className"].as_str().expect("class"))
        .collect();
    reported.sort_unstable();
    let expected = [
        "InheritedTestHolder",
        "InterfaceTestHolder",
        "NestedGroupHolder",
        "OuterGroupHolder",
        "StaticTestHolder",
    ]
    .map(|name| format!("shop.tests.nested.{name}"));
    assert_eq!(reported, expected);
}
