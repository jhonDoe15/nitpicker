//! Regression tests: DumbMethods merges the values a local holds from every path, so a signed byte stored on every
//! branch of a switch with a default, an if/else or a try body is seen at the use (#2691).
use std::process::Command;

fn rows(source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-merged-stores-{}", std::process::id()));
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
        .map(|f| {
            (
                f["line"].as_u64().expect("line"),
                f["rule"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn stores_on_every_path_hide_the_earlier_value() {
    let source = "public class A {
    static int g(int k) { return k; }
    public int s1(byte b, int k) { int v = 0; switch (k) { case 1: v = b; break; default: v = b; } return (v << 8) + v; }
    public int s4(byte b, int k) { int v = 5; if (k > 1) v = b; else v = b; return (v << 8) + v; }
    public int s9(byte b, int k) { int v = 0; try { v = b; } finally { k++; } return v + (k << 8); }
    public int n1(byte b, int k) { int v = 0; switch (k) { case 1: v = b; break; case 2: v = b; } return (v << 8) + v; }
    public int n2(byte b, int k) { int v = 5; if (k > 1) v = b; return (v << 8) + v; }
    public int n3(byte b, int k) { int v = 0; switch (k) { case 1: if (k > 3) break; v = b; break; default: v = b; } return (v << 8) + v; }
    public int n4(byte b, int k) { int v = 0; try { k = g(k); v = b; } catch (RuntimeException e) { k++; } return (v << 8) + v; }
}
";
    let found = rows(source);
    let add: Vec<u64> = found
        .iter()
        .filter(|(_, rule)| rule == "BIT_ADD_OF_SIGNED_BYTE")
        .map(|(line, _)| *line)
        .collect();
    assert_eq!(add, vec![3, 4, 5], "{found:?}");
}
