use serde_json::Value;
use std::path::Path;
use std::process::Command;

#[test]
fn only_a_test_that_needs_named_classes_is_reported() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("spring-context-width");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-context-width-{}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("spring-arch")
        .arg(&out)
        .arg(fixtures.join("main"))
        .arg(fixtures.join("test"))
        .arg("--classpath")
        .arg(fixtures.join("stubs"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let reported: Vec<(&str, &str)> = report["violations"]
        .as_array()
        .expect("violations")
        .iter()
        .filter(|row| row["rule"] == "spring-test-context-too-wide")
        .map(|row| {
            (
                row["className"].as_str().expect("class"),
                row["detail"].as_str().expect("detail"),
            )
        })
        .collect();
    assert_eq!(reported, [("shop.MockedCartTest", "Cart, PlainFormat")]);
}
