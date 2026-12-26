//! BinderIdentityRestoredDangerously reports only in a compile for Android (`-XDandroidCompatible=true`), which the
//! shared Error Prone rows never use, so the check shares the Android fixture. The rows below are what Error Prone
//! 2.50.0 reported for `tests/fixtures/errorprone-android/Identity.java` with that flag; without it Error Prone reports
//! nothing.
use std::path::Path;
use std::process::Command;

fn reports(options: &[&str]) -> Vec<(u64, u64)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-android");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-binder-identity-{}-{}.json",
        std::process::id(),
        options.len()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(options)
        .arg("--errorprone-only")
        .arg("BinderIdentityRestoredDangerously")
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut rows: Vec<(u64, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "BinderIdentityRestoredDangerously")
        .map(|finding| {
            assert!(finding["file"].as_str().expect("file").ends_with("Identity.java"));
            assert!(
                finding["message"]
                    .as_str()
                    .expect("message")
                    .starts_with("[BinderIdentityRestoredDangerously] A call to Binder.clearCallingIdentity()")
            );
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
fn restores_outside_any_try_are_reported_like_error_prone_in_an_android_compile() {
    let expected = vec![(9, 34), (63, 34), (69, 36), (75, 59), (84, 34), (88, 34)];
    assert_eq!(reports(&["--android-compatible"]), expected);
}

#[test]
fn a_compile_that_is_not_for_android_reports_nothing() {
    assert_eq!(reports(&[]), vec![]);
}
