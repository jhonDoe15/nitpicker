//! Value-lab differences between the engine and SpotBugs 4.9.8 (#2726).
use std::process::Command;

fn run_spotbugs(name: &str, java: &str, rules: &[&str]) -> Vec<(String, u64)> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-value-gaps-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("V.java"), java).expect("write java");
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
        .filter(|f| f["rule"].as_str().is_some_and(|r| rules.contains(&r)))
        .map(|f| {
            (
                f["rule"].as_str().expect("rule").to_string(),
                f["line"].as_u64().expect("line"),
            )
        })
        .collect()
}

#[test]
fn dropped_objects_hash_of_an_int_field_is_not_reported() {
    let java = r#"package p;
import java.util.Objects;
class V { int h; V(int x, byte t) { Objects.hash(h); } }
"#;
    let found = run_spotbugs("hash", java, &["RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT"]);
    assert!(found.is_empty(), "got {found:?}");
}

#[test]
fn boolean_built_from_null_comparisons_is_not_a_dead_store() {
    let java = r#"package p;
class V {
    void a(Object x, String s) { boolean b = x == null && s == null; }
    void c(Object x, String s) { boolean b = x != null || s != null; }
}
"#;
    let found = run_spotbugs("bool", java, &["DLS_DEAD_LOCAL_STORE"]);
    assert!(found.is_empty(), "got {found:?}");
}
