//! SpotBugs `RANGE_*` on package-private and protected fields: followed when no other file of the run stores into them (#2719).
use std::process::Command;

fn run(name: &str, files: &[(&str, &str)]) -> Vec<(String, u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-ranges-run-fields-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for (file, java) in files {
        std::fs::write(dir.join(file), java).expect("write java");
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
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str().is_some_and(|rule| rule.starts_with("RANGE_")))
        .map(|finding| {
            let rule = finding["rule"].as_str().expect("rule").to_string();
            (rule, finding["line"].as_u64().expect("line"), String::new())
        })
        .collect()
}

#[test]
fn package_private_fields_with_initializer_are_followed() {
    let java = r#"
public class A {
    int[] wide = new int[3];
    protected int[] narrow = {1, 2};
    int field() { return wide[5]; }
    int sub() { return narrow[2]; }
}
"#;
    let found = run("own_file", &[("A.java", java)]);
    let lines: Vec<u64> = found.iter().map(|(_, line, _)| *line).collect();
    assert_eq!(lines, vec![5, 6], "{found:?}");
}

#[test]
fn a_store_in_another_file_stops_the_field_being_followed() {
    let a = r#"
public class A {
    int[] wide = new int[3];
    int field() { return wide[5]; }
}
"#;
    let b = r#"
public class B {
    void grow(A a) { a.wide = new int[10]; }
}
"#;
    let found = run("other_file_store", &[("A.java", a), ("B.java", b)]);
    assert!(found.is_empty(), "{found:?}");
    let found = run("other_file_read_only", &[("A.java", a)]);
    assert_eq!(found.len(), 1, "{found:?}");
}
