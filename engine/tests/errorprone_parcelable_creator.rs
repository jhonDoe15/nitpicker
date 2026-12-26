//! ParcelableCreator reports only in a compile for Android (`-XDandroidCompatible=true`), so the check shares the Android
//! fixture. The rows below are what Error Prone 2.50.0 reported for `tests/fixtures/errorprone-android/Parcels.java`
//! with that flag; without it Error Prone reports nothing.
use std::path::Path;
use std::process::Command;

fn reports(options: &[&str]) -> Vec<(u64, u64)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-android");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-parcelable-creator-{}-{}.json",
        std::process::id(),
        options.len()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(options)
        .arg("--errorprone-only")
        .arg("ParcelableCreator")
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
        .filter(|finding| finding["rule"] == "ParcelableCreator")
        .map(|finding| {
            assert!(finding["file"].as_str().expect("file").ends_with("Parcels.java"));
            assert!(
                finding["message"]
                    .as_str()
                    .expect("message")
                    .starts_with("[ParcelableCreator] Detects classes which implement Parcelable")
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
fn classes_without_a_matching_public_static_creator_are_reported_like_error_prone_in_an_android_compile() {
    let expected = vec![
        (16, 10),
        (22, 10),
        (30, 10),
        (34, 10),
        (38, 10),
        (48, 10),
        (66, 10),
        (93, 10),
        (101, 3),
    ];
    assert_eq!(reports(&["--android-compatible"]), expected);
}

#[test]
fn a_compile_that_is_not_for_android_reports_nothing() {
    assert_eq!(reports(&[]), vec![]);
}
