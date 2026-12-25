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
const RIDE: &str = "package grown;
import jakarta.persistence.*;
import java.time.*;
import java.util.List;
import org.hibernate.annotations.CreationTimestamp;
import org.springframework.data.jpa.repository.JpaRepository;
@Entity
public class Ride {
public interface Rides extends JpaRepository<Ride, Long> {
List<Ride> findByC0Between(LocalDateTime from, LocalDateTime to); }
private Rides rides;
List<Ride> first(LocalDate from, LocalDate to) { return rides.findByC0Between(from.atStartOfDay(), to.atStartOfDay()); }
List<Ride> second(LocalDate from, LocalDate to) { return rides.findByC0Between(from.atStartOfDay(), to.atStartOfDay()); }
@Id private Long id;
@CreationTimestamp private LocalDateTime c0;";
const RULE: &str = "LastDayLeftOut";
const FOLDER: &str = "left_out_day";
const YARD: Cases = Cases {
    folder: FOLDER,
    package: "yard",
    name: "yard",
};

#[test]
fn conditions_on_other_rows_are_not_one_range() {
    assert_eq!(places(&YARD.rows(&[]), RULE), YARD.marked());
}

#[test]
fn a_module_that_another_module_uses_is_silent() {
    let root = work_folder(FOLDER, "yard-used");
    let files = std::fs::read_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/left_out_day/cases/yard"
    ));
    let sources: Vec<_> = files.expect("cases").map(|file| file.expect("case").path()).collect();
    assert!(!places(&timed(&root, FOLDER, &sources, &[]).0, RULE).is_empty());

    let (yard, stubs) = (root.join("cases"), root.join("stubs"));
    let module = |name: &str, main: &str, classpath: &[_], dependency: &[_]| {
        json!({ "id": name, "main": [root.join(main)], "classpath": classpath, "dependency": dependency,
                "output": root.join(format!("{name}.json")), "dump": root.join(format!("{name}.dump")) })
    };
    let web = module("web", "resources", &[&yard, &stubs], &[&yard]);
    let request = root.join("request.json");
    std::fs::write(
        &request,
        json!({ "modules": [web, module("yard", "cases", &[&stubs], &[])] }).to_string(),
    )
    .expect("request");
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("effects")
        .arg(&request)
        .output();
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

fn found_with_a_chain_of(columns: usize, last: &str) -> usize {
    let root = work_folder(FOLDER, &format!("chain-{columns}"));
    let source = root.join("Ride.java");
    let fields: String = (1..=columns)
        .map(|at| format!("private LocalDateTime c{at};\n"))
        .collect();
    let copies: String = (0..columns).map(|at| format!("c{at} = c{};\n", at + 1)).collect();
    std::fs::write(
        &source,
        format!("{RIDE}\n{fields}void copy() {{\n{copies}c{columns} = {last};\n}}\n}}\n"),
    )
    .expect("source");
    places(&timed(&root, FOLDER, &[source], &[]).0, RULE).len()
}

#[test]
fn a_column_with_writes_beyond_the_limit_is_silent_for_every_range() {
    assert_eq!(found_with_a_chain_of(5, "LocalDateTime.now()"), 2);
    assert_eq!(found_with_a_chain_of(6, "LocalDate.now().atStartOfDay()"), 0);
    assert_eq!(found_with_a_chain_of(90, "LocalDate.now().atStartOfDay()"), 0);
}
