//! CollectionIncompatibleType on the two shapes the fixtures could not cover: a method reference on a qualified `super`
//! and an anonymous class as the argument, which javac prints with an empty type name.
use std::process::Command;

fn reports(source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-collection-tail-{}", std::process::id()));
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
        .filter(|finding| finding["rule"] == "CollectionIncompatibleType")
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
import java.util.ArrayList;
import java.util.List;
import java.util.function.Predicate;

class Cases extends ArrayList<Integer> {
  Predicate<Long> qualified = Cases.super::contains;
  Predicate<Integer> fine = Cases.super::contains;
  boolean anonymous(List<String> strings, List<Object> objects, List<Runnable> runnables) {
    return strings.contains(new Object() {}) | objects.contains(new Object() {}) | runnables.contains(new Runnable() { public void run() {} });
  }
}
";

#[test]
fn qualified_super_method_references_and_anonymous_arguments_are_reported() {
    let rows = reports(SOURCE);
    let lines: Vec<u64> = rows.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, vec![7, 10], "{rows:?}");
    assert!(
        rows[0].1.contains("'Cases.super::contains'")
            && rows[0]
                .1
                .contains("its type Long is not compatible with its collection's type argument Integer"),
        "{}",
        rows[0].1
    );
    assert!(
        rows[1]
            .1
            .contains("its type  is not compatible with its collection's type argument String"),
        "{}",
        rows[1].1
    );
}
