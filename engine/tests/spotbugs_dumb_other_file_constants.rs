//! Regression tests: DumbMethods folds `static final` constants declared in another source file of the project,
//! for every numeric type (#2690).
use std::process::Command;

/// The `(line, rule)` of each finding in a program made of the given files.
fn found(name: &str, files: &[(&str, &str)]) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-other-file-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for (file, source) in files {
        std::fs::write(dir.join(file), source).expect("write source");
    }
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
        .filter(|finding| finding["file"].as_str().is_some_and(|file| file.ends_with("A.java")))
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
fn constants_of_other_files_are_folded() {
    let files = [
        ("K.java", "public class K { public static final int HI = 0xFF00; }\n"),
        (
            "K2.java",
            "class K2 { static final int MAXI = Integer.MAX_VALUE; static final long BL = 0x100000000L; }\n",
        ),
        ("KI.java", "public interface KI { double D = 0.1; }\n"),
        (
            "A.java",
            "import java.math.BigDecimal;
public class A implements KI {
    public int constK(byte b) { return K.HI | b; }
    public int c7(byte b) { return b + K.HI; }
    public boolean a7(byte b) { return b == K.HI; }
    public boolean v2(int x) { return x <= K2.MAXI; }
    public boolean w2(int x) { return x == K2.BL; }
    Object b6() { return new BigDecimal(KI.D); }
    Object b7() { return new BigDecimal(D); }
}
",
        ),
    ];
    let rows = found("consts", &files);
    for (line, rule) in [
        (3, "BIT_IOR_OF_SIGNED_BYTE"),
        (4, "BIT_ADD_OF_SIGNED_BYTE"),
        (5, "INT_BAD_COMPARISON_WITH_SIGNED_BYTE"),
        (6, "INT_VACUOUS_COMPARISON"),
        (7, "INT_BAD_COMPARISON_WITH_INT_VALUE"),
        (8, "DMI_BIGDECIMAL_CONSTRUCTED_FROM_DOUBLE"),
        (9, "DMI_BIGDECIMAL_CONSTRUCTED_FROM_DOUBLE"),
    ] {
        assert!(
            rows.contains(&(line, rule.to_string())),
            "missing {rule} on line {line}: {rows:?}"
        );
    }
}
