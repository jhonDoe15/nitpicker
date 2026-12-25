//! `LastDayLeftOut` (#6191): two conditions are one range only when both have to hold for the same row, and a module
//! that other modules of the build use cannot know which day they pass on.
mod effects_cases;

use effects_cases::{Cases, places, timed, work_folder};
use serde_json::{Value, json};
use std::process::Command;

const RULE: &str = "LastDayLeftOut";
const FOLDER: &str = "left_out_day";
const YARD: Cases = Cases { folder: FOLDER, package: "yard", name: "yard" };

#[test]
fn conditions_on_other_rows_are_not_one_range() {
    assert_eq!(places(&YARD.rows(&[]), RULE), YARD.marked());
}

#[test]
fn a_module_that_another_module_uses_is_silent() {
    let root = work_folder(FOLDER, "yard-used");
    let files = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/left_out_day/cases/yard"));
    let sources: Vec<_> = files.expect("cases").map(|file| file.expect("case").path()).collect();
    assert!(!places(&timed(&root, FOLDER, &sources, &[]).0, RULE).is_empty());

    let (yard, stubs) = (root.join("cases"), root.join("stubs"));
    let module = |name: &str, main: &str, classpath: &[_], dependency: &[_]| {
        json!({ "id": name, "main": [root.join(main)], "classpath": classpath, "dependency": dependency,
                "output": root.join(format!("{name}.json")), "dump": root.join(format!("{name}.dump")) })
    };
    let web = module("web", "resources", &[&yard, &stubs], &[&yard]);
    let request = root.join("request.json");
    std::fs::write(&request, json!({ "modules": [web, module("yard", "cases", &[&stubs], &[])] }).to_string())
        .expect("request");
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg("effects").arg(&request).output();
    assert!(run.expect("engine runs").status.success());
    let report = std::fs::read_to_string(root.join("yard.json")).expect("report");
    let report: Value = serde_json::from_str(&report).expect("json");
    assert_eq!(places(report["violations"].as_array().expect("rows"), RULE), []);
}
