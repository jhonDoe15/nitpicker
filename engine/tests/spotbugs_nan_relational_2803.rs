//! Regression test for #2803: FE_TEST_IF_EQUAL_TO_NOT_A_NUMBER also counts `<` and `>` against a NaN constant.
//! Expected rows are SpotBugs 4.9.8's.
use std::collections::BTreeSet;
use std::process::Command;

fn nan_rows(source: &str) -> BTreeSet<(u64, String, u64)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-sb-2803-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p")).expect("create temp dir");
    std::fs::write(dir.join("p/Case.java"), source).expect("write java file");
    let out = dir.with_extension("json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success(), "engine failed");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_dir_all(&dir);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "FE_TEST_IF_EQUAL_TO_NOT_A_NUMBER")
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
                finding["data"]["priority"].as_u64().expect("priority"),
            )
        })
        .collect()
}

#[test]
fn relational_comparison_with_nan_is_a_doomed_test() {
    let src = r#"package p;
class Case implements java.util.Comparator<double[]> {
    public int compare(double[] x, double[] y) {
        double a = x[0];
        if (a > Double.NaN) return 1;
        if (a < Double.NaN) return -1;
        return 0;
    }
    boolean plain(double a, double b) { return a < b; }
}
"#;
    let expected: BTreeSet<_> = [(
        5,
        "Doomed test for equality to NaN in p.Case.compare(double[], double[])".to_string(),
        1,
    )]
    .into_iter()
    .collect();
    assert_eq!(nan_rows(src), expected);
}
