//! ModifyingCollectionWithItself in a record's compact constructor: the record components are the fields, so the fix is
//! `this.c.addAll(c);` rather than removing the line.
use std::process::Command;

fn messages(source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-engine-collection-self-record-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("Cases.java"), source).expect("source");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_ErrorProne", "--out"])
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
        .filter(|finding| finding["rule"] == "ModifyingCollectionWithItself")
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

const SOURCE: &str = "package p;
import java.util.List;

record Cases(List<Integer> items, int count) {
  Cases {
    items.addAll(items);
  }
}
";

#[test]
fn compact_constructor_suggests_the_component_field() {
    let rows = messages(SOURCE);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, 6);
    assert!(
        rows[0].1.contains("Did you mean 'this.items.addAll(items);'?"),
        "{}",
        rows[0].1
    );
}
