//! Regression tests for SpotBugs `IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN` on double/nested assignments (#2774).
use std::process::Command;

fn run_spotbugs(name: &str, java: &str, rules: &[&str]) -> Vec<(String, u64, String)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-tail-dead-{name}-{}-{run}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let source = dir.join("V.java");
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
        .filter(|finding| {
            finding["rule"]
                .as_str()
                .is_some_and(|rule| rules.contains(&rule))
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

#[test]
fn issue_2774_double_assignment_reports_ip_parameter_is_dead_but_overwritten() {
    let java = r#"package p;
public class V {
    int a4(int v) { v = v = 3; return v; }
}
"#;
    let found = run_spotbugs(
        "issue_2774",
        java,
        &[
            "IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN",
            "SA_LOCAL_DOUBLE_ASSIGNMENT",
        ],
    );
    assert!(
        found.contains(&(
            "IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN".to_string(),
            3,
            "The parameter v to p.V.a4(int) is dead upon entry but overwritten".to_string(),
        )),
        "expected IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN, got {found:?}"
    );
    assert!(
        found.contains(&(
            "SA_LOCAL_DOUBLE_ASSIGNMENT".to_string(),
            3,
            "Double assignment of v in p.V.a4(int)".to_string(),
        )),
        "expected SA_LOCAL_DOUBLE_ASSIGNMENT, got {found:?}"
    );
}

#[test]
fn nested_and_chained_parameter_overwrites_report_ip_parameter_is_dead_but_overwritten() {
    let java = r#"package p;
public class V {
    int paren(int v) { v = (v = 3); return v; }
    int triple(int v) { v = v = v = 3; return v; }
    String ref(String v) { v = v = "a"; return v; }
    int expr(int v) { v = (v = 3) + 1; return v; }
}
"#;
    let found = run_spotbugs(
        "nested_chained",
        java,
        &["IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN"],
    );
    assert_eq!(
        found,
        vec![
            (
                "IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN".to_string(),
                3,
                "The parameter v to p.V.paren(int) is dead upon entry but overwritten".to_string(),
            ),
            (
                "IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN".to_string(),
                4,
                "The parameter v to p.V.triple(int) is dead upon entry but overwritten".to_string(),
            ),
            (
                "IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN".to_string(),
                5,
                "The parameter v to p.V.ref(String) is dead upon entry but overwritten".to_string(),
            ),
            (
                "IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN".to_string(),
                6,
                "The parameter v to p.V.expr(int) is dead upon entry but overwritten".to_string(),
            ),
        ]
    );
}

#[test]
fn single_live_overwrite_and_read_before_double_assignment_do_not_report() {
    let java = r#"package p;
public class V {
    int single(int v) { v = 3; return v; }
    int readFirst(int v) { int x = v; v = v = 3; return x + v; }
}
"#;
    let found = run_spotbugs("negative", java, &["IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN"]);
    assert!(
        found.is_empty(),
        "expected no IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN findings, got {found:?}"
    );
}
