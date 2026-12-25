//! `EntityReloadedAfterBulkUpdate` (#5020): `fixtures/effects/classes/stale` is `fixtures/effects/src/stale` compiled
//! with `javac -g -proc:none --release 21` against `stale_stubs`. `Fine`, `FinePages` and `Plain` hold the look-alikes.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn classes(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/effects/classes")
        .join(name)
}

#[test]
fn only_an_entity_loaded_again_after_its_row_changed_is_reported() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-stale");
    std::fs::create_dir_all(&folder).expect("work folder");
    let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
    let text = format!(
        "main {}\nclasspath {}\n",
        classes("stale").display(),
        classes("stale_stubs").display()
    );
    std::fs::write(&input, text).expect("input");
    let _ = std::fs::remove_file(&output);
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "effects",
            "--input",
            input.to_str().expect("path"),
            "--output",
            output.to_str().expect("path"),
        ])
        .output()
        .expect("engine runs");
    assert!(
        run.status.success(),
        "engine failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    let rows = report["violations"].as_array().expect("rows").iter();
    let mut found: Vec<String> = rows
        .filter(|row| row["rule"] == "EntityReloadedAfterBulkUpdate")
        .map(|row| format!("{} {} {}", row["method"], row["form"], row["property"]).replace('"', ""))
        .collect();
    found.sort();
    let expected = [
        "Notes.built shared title",
        "Notes.columns shared state",
        "Notes.copied shared title",
        "Notes.eitherQuery shared votes",
        "Notes.foundByTitle shared votes",
        "Notes.mapped shared title",
        "Notes.otherFinders shared votes",
        "Notes.ownIdentifier shared title",
        "Notes.renamed shared title",
        "Notes.separateUpdate callback title",
        "Notes.throughBean shared title",
        "Notes.throughHelpers shared title",
        "Pages.card shared title",
        "Pages.defaultFinder shared title",
        "Pages.nullable shared title",
        "Pages.present shared title",
        "Pages.secondField shared text",
        "Pages.separateBean apart title",
        "Pages.switched shared title",
        "Pages.writtenBack shared title",
    ];
    assert_eq!(found, expected);
}
