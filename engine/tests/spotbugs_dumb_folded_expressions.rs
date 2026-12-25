//! Regression tests: DumbMethodInvocations fold the constant expressions SpotBugs sees folded or loaded: a ternary
//! with a NaN comparison, an instance field initializer, a ternary of mixed widths, constant text joined with a
//! number (#2696).
use std::process::Command;

/// The `(line, rule)` of each finding in a one-file program.
fn found(source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-folded-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("A.java"), source).expect("write source");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut rows: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["rule"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn constant_expressions_are_folded() {
    let rows = found(
        "import java.math.BigDecimal;
import java.sql.DriverManager;
public class A {
    static final String ROOT = \"r\";
    double nonfinal = 0.1;
    Object b26() { return new BigDecimal(Double.NaN > 0 ? 1 : 0.1); }
    Object b4() { return new BigDecimal(nonfinal); }
    Object l28(int i) { return Double.longBitsToDouble(true ? i : 1L); }
    Object d12() throws Exception { return DriverManager.getConnection(\"u\", \"n\", ROOT + 1); }
    Object d22() throws Exception { return DriverManager.getConnection(\"u\", \"n\", 1 + \"\"); }
}
",
    );
    for (line, rule) in [
        (6, "DMI_BIGDECIMAL_CONSTRUCTED_FROM_DOUBLE"),
        (7, "DMI_BIGDECIMAL_CONSTRUCTED_FROM_DOUBLE"),
        (8, "DMI_LONG_BITS_TO_DOUBLE_INVOKED_ON_INT"),
        (9, "DMI_CONSTANT_DB_PASSWORD"),
        (10, "DMI_CONSTANT_DB_PASSWORD"),
    ] {
        assert!(
            rows.contains(&(line, rule.to_string())),
            "missing {rule} on line {line}: {rows:?}"
        );
    }
}
