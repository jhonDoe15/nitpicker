//! `OverrideDropsBaseState` on `fixtures/effects-inheritance`, compiled here: each reported shape next to the
//! legitimate code that looks like it.
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn rows() -> Vec<(String, String, String)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects-inheritance");
    let sources = ["Cases.java", "Door.java", "SideDoor.java"].map(|name| fixtures.join(name));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-inheritance");
    let classes = folder.join("classes");
    std::fs::create_dir_all(&classes).expect("work folder");
    let compiled = Command::new("javac")
        .arg("-g")
        .arg("-d")
        .arg(&classes)
        .args(&sources)
        .status()
        .expect("javac runs");
    assert!(compiled.success());
    let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
    std::fs::write(&input, format!("main {}\n", classes.display())).expect("input");
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "effects",
            "--input",
            input.to_str().expect("path"),
            "--output",
            output.to_str().expect("path"),
        ])
        .status()
        .expect("engine runs");
    assert!(run.success());
    let report: Value = serde_json::from_str(&std::fs::read_to_string(output).expect("report")).expect("json");
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or("").to_string();
    report["violations"]
        .as_array()
        .expect("rows")
        .iter()
        .filter(|row| row["rule"] == "OverrideDropsBaseState")
        .map(|row| (text(row, "method"), text(row, "field"), text(row, "reader")))
        .collect()
}

#[test]
fn reports_only_an_override_that_starves_an_inherited_reader() {
    let mut found = rows();
    found.sort();
    let wanted = [
        ("Group.render", "renders", "renderCount"),
        ("OwnLazy.value", "cached", "length"),
        ("OwnStore.register", "entries", "size"),
        ("Pantry.stock", "items", "stocked"),
        ("Replaced.get", "used", "unused"),
        ("SideDoor.admit", "names", "admitted"),
        ("TextBox.put", "last", "last"),
    ];
    let wanted: Vec<_> = wanted
        .iter()
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect();
    assert_eq!(found, wanted);
}
