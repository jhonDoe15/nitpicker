//! `LastDayLeftOut` (#6191): two conditions are one range only when both have to hold for the same row, and a module
//! that other modules of the build use cannot know which day they pass on.
mod effects_cases;

use effects_cases::{Cases, places, timed, work_folder};
use serde_json::{Value, json};
use std::process::Command;
use std::time::Duration;

const REPOSITORY: &str = "package grown;
import java.time.*;
import java.util.List;
import yard.*;
public class Grown {
private Cleanings cleanings;
public static class Asked { private LocalDate from, to; LocalDate getFrom() { return from; } LocalDate getTo() { return to; } }
public List<Cleaning> done(Asked asked) {
return cleanings.search(asked.getFrom().atStartOfDay(), end(asked)); }";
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

#[test]
fn a_day_that_is_made_again_from_its_parts_does_not_double_the_work() {
    let root = work_folder(FOLDER, "made-again");
    let source = root.join("Grown.java");
    let step = "day = LocalDate.of(day.getYear(), day.getMonthValue(), day.getDayOfMonth());\n".repeat(20);
    let end = format!(
        "static LocalDateTime end(Asked asked) {{\nLocalDate day = asked.getTo();\n{step}return day.atStartOfDay(); }}"
    );
    std::fs::write(&source, format!("{REPOSITORY}\n{end}\n}}\n")).expect("source");
    let yard = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/left_out_day/cases/yard");
    let used = ["Cleaning.java", "Cleanings.java"].map(|name| std::path::Path::new(yard).join(name));
    let (_, taken) = timed(&root, FOLDER, &[&used[..], &[source]].concat(), &[]);
    assert!(taken < Duration::from_secs(5), "{taken:?}");
}
