//! UG_SYNC_SET_UNSYNC_GET with overloads, measured against SpotBugs 4.9.8 (#2617).
use std::collections::BTreeSet;
use std::process::Command;

type Row = (String, u64, String);

fn analyze(name: &str, source: &str) -> BTreeSet<Row> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-unsync-get-{name}-{}-{run}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join(format!("{name}.java"));
    std::fs::write(&file, source).expect("write source");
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
        .filter(|finding| {
            finding["rule"]
                .as_str()
                .is_some_and(|rule| rule.starts_with("UG_"))
        })
        .map(|finding| {
            (
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect()
}

/// SpotBugs keeps the last unsynchronized getter and the last synchronized setter per suffix, so
/// overloads report once, on the last pair; a private or synchronized getter never takes the slot.
#[test]
fn overloads_report_once_on_the_last_pair() {
    let source = r#"public class C {
    private int x;
    public int getX(int d) { return x + d; }
    public synchronized int getX() { return x; }
    public int getX(long d) { return x; }
    private int getX(String s) { return x; }
    public synchronized void setX(int v) { x = v; }
    public synchronized void setX(String v) { x = 1; }
    public void setX(long v) { x = 1; }
}
"#;
    let found = analyze("C", source);
    let expected: BTreeSet<Row> = [(
        "UG_SYNC_SET_UNSYNC_GET".to_string(),
        5,
        "C.getX(long) is unsynchronized, C.setX(String) is synchronized".to_string(),
    )]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}

/// A static getter next to a synchronized instance setter is not reported.
#[test]
fn static_getter_is_not_reported() {
    let source = r#"public class D {
    private static int x;
    private int y;
    public synchronized void setY(int v) { y = v; }
    public static int getY() { return x; }
}
"#;
    assert!(analyze("D", source).is_empty());
}
