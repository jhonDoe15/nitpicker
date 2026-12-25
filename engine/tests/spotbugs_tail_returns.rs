//! Regression tests for SpotBugs `RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT` on a run method that only reads a
//! collection and on a JDK collection copy constructor (#2828).
use std::process::Command;

fn run_spotbugs(name: &str, java: &str, rules: &[&str]) -> Vec<(String, u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-tail-returns-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("G.java"), java).expect("write java");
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
        .filter(|finding| finding["rule"].as_str().is_some_and(|rule| rules.contains(&rule)))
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
fn issue_2828_ignored_collection_reads_and_copies_report_no_side_effect() {
    let java = r#"package p;
import java.util.ArrayList;
import java.util.List;

public class G {
    List<String> list = new ArrayList<>();
    int listSize() { return list.size(); }
    void ignoresSize() { listSize(); }
    void ignoresCopy() { new ArrayList<>(list); }
}
"#;
    let found = run_spotbugs("issue_2828", java, &["RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT"]);
    let rule = "RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT".to_string();
    assert_eq!(
        found,
        vec![
            (
                rule.clone(),
                8,
                "Return value of listSize() ignored, but method has no side effect".to_string()
            ),
            (
                rule,
                9,
                "Return value of new java.util.ArrayList(Collection) ignored, but method has no side effect"
                    .to_string()
            ),
        ]
    );
}

/// SpotBugs throws on a dropped `clone()` of an array and reports nothing more in the class: not after the call, not
/// in the methods javac writes after it, but still before it (#2758).
#[test]
fn issue_2758_dropped_array_clone_ends_the_ignored_call_reports_of_its_class() {
    let java = r#"package p;
public class G {
    Object o2;
    Object[] arr = {};
    Object value() { return o2; }
    boolean before() { value(); return true; }
    boolean crash() { value(); arr.clone(); return true; }
    boolean after() { value(); return true; }
    Runnable later = () -> value();
    static class Inner {
        Object value() { return null; }
        boolean own() { value(); return true; }
    }
}
"#;
    let found = run_spotbugs("issue_2758", java, &["RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT"]);
    let lines: Vec<u64> = found.iter().map(|(_, line, _)| *line).collect();
    assert_eq!(lines, vec![6, 7, 12], "{found:?}");
}
