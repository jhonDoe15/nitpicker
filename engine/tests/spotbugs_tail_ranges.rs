//! Regression tests for SpotBugs `RANGE_ARRAY_INDEX` on `public` / interface / `volatile` array fields (#2759).
use std::process::Command;

fn run_range_array_index(name: &str, java: &str) -> Vec<(u64, String)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-tail-ranges-{name}-{}-{run}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let source = dir.join("A.java");
    std::fs::write(&source, java).expect("write java");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success(), "engine failed for {name}");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("RANGE_ARRAY_INDEX"))
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect()
}

#[test]
fn issue_2759_public_static_final_empty_array_not_reported() {
    let java = r#"
import java.text.DateFormat;
import java.util.Date;

public class A {
    public static final DateFormat[] F1 = {};
    void use() { F1[0].format(new Date()); }
}
"#;
    let found = run_range_array_index("issue_2759", java);
    assert!(
        found.is_empty(),
        "expected no RANGE_ARRAY_INDEX findings, got {found:?}"
    );
}

#[test]
fn public_interface_and_volatile_fields_skip_field_summary_but_still_check_negative_index() {
    let java = r#"
interface I {
    int[] IFACE = {};
}

public class A {
    public static final int[] PUB_STATIC = new int[2];
    public final int[] PUB_INST = {};
    private volatile int[] VOL = new int[2];

    int pubStaticOut() { return PUB_STATIC[2]; }
    int pubInstOut() { return PUB_INST[0]; }
    int ifaceOut() { return I.IFACE[0]; }
    int volOut() { return VOL[2]; }
    int pubStaticNeg() { return PUB_STATIC[-1]; }
}
"#;
    let found = run_range_array_index("public_interface_volatile", java);
    assert_eq!(found, vec![(15, "Array index is out of bounds: -1".to_string())]);
}

#[test]
fn non_public_final_arrays_and_public_compile_time_constant_indexes_still_reported() {
    let java = r#"
public class A {
    static final int[] PKG_EMPTY = {};
    private static final int[] PRIV_EMPTY = {};
    protected static final int[] PROT_EMPTY = {};
    public static final int N = 5;

    int pkg() { return PKG_EMPTY[0]; }
    int priv() { return PRIV_EMPTY[0]; }
    int prot() { return PROT_EMPTY[0]; }
    int constIdx() { int[] a = new int[2]; return a[N]; }
}
"#;
    let found = run_range_array_index("non_public_and_const_idx", java);
    assert_eq!(
        found,
        vec![
            (8, "Array index is out of bounds: 0".to_string()),
            (9, "Array index is out of bounds: 0".to_string()),
            (10, "Array index is out of bounds: 0".to_string()),
            (11, "Array index is out of bounds: 5".to_string()),
        ]
    );
}

#[test]
fn issue_2720_compound_stores_keep_known_local_values() {
    let java = r#"
public class A {
    int compound() { int[] a = new int[3]; int i = 1; i += 4; return a[i]; }
    int increment() { int[] a = new int[3]; int i = 2; i++; i++; return a[i]; }
    int inRange() { int[] a = new int[3]; int i = 1; i += 1; return a[i]; }
    int unknown(int n) { int[] a = new int[3]; int i = 1; i += n; return a[i]; }
}
"#;
    let found = run_range_array_index("issue_2720", java);
    let lines: Vec<u64> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, vec![3, 4], "got {found:?}");
    assert!(found[0].1.ends_with("5") && found[1].1.ends_with("4"), "got {found:?}");
}

fn run_rule(name: &str, rule: &str, java: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-ranges-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("A.java"), java).expect("write java");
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
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some(rule))
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["data"]["symbol"].as_str().expect("symbol").to_string(),
            )
        })
        .collect()
}

/// #2721: a field stored with a more specific class is called on that class, so the finding names `PrintStream`.
#[test]
fn issue_2721_field_stored_type_names_called_class() {
    let java = r#"
import java.io.IOException;
import java.io.OutputStream;

public class A {
    static OutputStream out = System.out;
    void receiver() throws IOException { byte[] b = new byte[4]; out.write(b, 0, 9); }
}
"#;
    let found = run_rule("issue_2721", "RANGE_ARRAY_LENGTH", java);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].1.contains("java.io.PrintStream.write(byte[], int, int)"),
        "{found:?}"
    );
}
