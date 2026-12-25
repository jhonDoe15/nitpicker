//! RectIntersectReturnValueIgnored reports a dropped `Rect.intersect` call only in a compile for Android
//! (`-XDandroidCompatible=true`), which the shared Error Prone rows never use, so the check shares the Android fixture.
//! A method reference to it where a function without a result is expected is reported without the flag too. The rows
//! below are what Error Prone 2.50.0 reported for `tests/fixtures/errorprone-android/Rects.java` with and without it.
use std::path::Path;
use std::process::Command;

fn reports(options: &[&str]) -> Vec<(u64, u64)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-android");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-rect-intersect-{}-{}.json",
        std::process::id(),
        options.len()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(options)
        .arg("--errorprone-only")
        .arg("RectIntersectReturnValueIgnored")
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut rows: Vec<(u64, u64)> =
        report["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .filter(|finding| finding["rule"] == "RectIntersectReturnValueIgnored")
            .map(|finding| {
                assert!(finding["file"].as_str().expect("file").ends_with("Rects.java"));
                assert!(finding["message"].as_str().expect("message").starts_with(
                    "[RectIntersectReturnValueIgnored] Return value of android.graphics.Rect.intersect()"
                ));
                (
                    finding["line"].as_u64().expect("line"),
                    finding["column"].as_u64().expect("column"),
                )
            })
            .collect();
    rows.sort_unstable();
    rows
}

#[test]
fn dropped_intersect_calls_and_void_method_references_are_reported_like_error_prone_in_an_android_compile() {
    let expected = vec![(10, 19), (11, 19), (31, 44), (33, 21), (42, 30)];
    assert_eq!(reports(&["--android-compatible"]), expected);
}

#[test]
fn a_compile_that_is_not_for_android_reports_only_the_method_reference() {
    assert_eq!(reports(&[]), vec![(42, 30)]);
}
