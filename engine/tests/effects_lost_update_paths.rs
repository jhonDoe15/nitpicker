mod effects_cases;

use effects_cases::{Cases, places, timed, work_folder};
use serde_json::Value;
use std::path::Path;

const RULE: &str = "LostUpdate";

fn cases<'a>(name: &'a str, package: &'a str) -> Cases<'a> {
    Cases {
        folder: "lost_update_paths",
        package,
        name,
    }
}

fn rows(package: &str, url: &str) -> Vec<Value> {
    rows_with(
        package,
        package,
        &[("application.properties", &format!("spring.datasource.url={url}"))],
    )
}

fn rows_with(name: &str, package: &str, settings: &[(&str, &str)]) -> Vec<Value> {
    cases(name, package).rows(settings)
}

fn reported(package: &str, url: &str) -> Vec<(String, u64)> {
    places(&rows(package, url), RULE)
}

fn marked(package: &str) -> Vec<(String, u64)> {
    cases(package, package).marked()
}

#[test]
fn a_change_is_followed_through_beans_helpers_streams_and_keys() {
    assert_eq!(reported("bank", "jdbc:postgresql://db/bank"), marked("bank"));
}

#[test]
fn a_row_that_a_mapper_or_sql_stores_is_followed() {
    assert_eq!(reported("mapped", "jdbc:mysql://db/stock"), marked("mapped"));
}

#[test]
fn a_store_that_check_then_write_reports_is_named() {
    let rows = rows("checked", "jdbc:postgresql://db/shop");
    let of = |rule: &str| {
        rows.iter()
            .filter(|row| row["rule"] == rule)
            .cloned()
            .collect::<Vec<_>>()
    };
    let methods = |rows: &[Value]| rows.iter().map(|row| row["method"].to_string()).collect::<Vec<_>>();
    assert_eq!(methods(&of("CheckThenWriteWithoutLock")), ["\"Till.useOnceMore\""]);
    let lost = of("LostUpdate");
    assert_eq!(methods(&lost), ["\"Till.useOnceMore\"", "\"Till.count\""]);
    assert_eq!(lost[0]["alsoReportedBy"], "CheckThenWriteWithoutLock");
    assert_eq!(lost[1].get("alsoReportedBy"), None);
}

#[test]
fn jobs_and_listeners_that_run_alone_count_only_when_another_one_writes_too() {
    assert_eq!(reported("alone", "jdbc:postgresql://db/meters"), marked("alone"));
}

#[test]
fn a_listener_that_runs_inside_the_publisher_is_left_alone() {
    assert_eq!(reported("events", "jdbc:postgresql://db/meters"), marked("events"));
}

#[test]
fn guards_in_code_annotations_and_definitions_are_known() {
    assert_eq!(reported("guarded", "jdbc:postgresql://db/meters"), marked("guarded"));
}

#[test]
fn rows_that_no_other_request_changes_are_left_alone() {
    assert_eq!(reported("rows", "jdbc:postgresql://db/meters"), marked("rows"));
}

#[test]
fn a_strict_level_of_quarkus_or_an_xml_pool_is_read() {
    let url = "spring.datasource.url=jdbc:postgresql://db/meters";
    let quarkus = "quarkus.datasource.jdbc.url=jdbc:postgresql://db/meters";
    let level = |level: &str| format!("{quarkus}\nquarkus.datasource.jdbc.transaction-isolation-level={level}");
    let pool = |level: &str| format!("<bean><property name=\"transactionIsolation\" value=\"{level}\"/></bean>");
    let inside = |name: &str, settings: &[(&str, &str)]| {
        let rows = rows_with(name, "rows", settings);
        rows.iter()
            .filter(|row| row["rule"] == "LostUpdate" && row["reason"] != "none")
            .count()
    };
    assert_eq!(
        inside("quarkus-strict", &[("application.properties", &level("serializable"))]),
        0
    );
    assert_eq!(
        inside("quarkus", &[("application.properties", &level("read-committed"))]),
        5
    );
    let strict = pool("TRANSACTION_SERIALIZABLE");
    assert_eq!(
        inside("xml-strict", &[("application.properties", url), ("beans.xml", &strict)]),
        0
    );
    let plain = pool("TRANSACTION_READ_COMMITTED");
    assert_eq!(
        inside("xml", &[("application.properties", url), ("beans.xml", &plain)]),
        5
    );
}

fn seconds_for(name: &str, members: &str) -> (Vec<Value>, f64) {
    let root = work_folder("lost_update_paths", name);
    let source = root.join("Many.java");
    let imports = ["java.util.*", "java.util.concurrent.locks.ReentrantLock"].map(|class| format!("import {class};\n"));
    let fields = "Meters meters; ReentrantLock lock; Map<Object, Object> next;";
    let text = format!(
        "package rows;\n{}public class Many {{ {fields}\n{members} }}\n",
        imports.concat()
    );
    std::fs::write(&source, text).expect("source");
    let rows = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lost_update_paths/cases/rows");
    let sources = [rows.join("Meter.java"), rows.join("Meters.java"), source];
    let settings = [(
        "application.properties",
        "spring.datasource.url=jdbc:postgresql://db/meters",
    )];
    let (report, taken) = timed(&root, "lost_update_paths", &sources, &settings);
    (
        report.into_iter().filter(|row| row["rule"] == RULE).collect(),
        taken.as_secs_f64(),
    )
}

const CHANGE: &str = "{ Meter m = meters.findById(id).orElseThrow(); m.coins += 1; meters.save(m); }";

fn doubling(levels: usize) -> String {
    let level = |at: usize| {
        format!(
            "private void a{at}(Long id) {{ a{next}(id); a{next}(id); }}\n",
            next = at + 1
        )
    };
    (0..levels)
        .map(level)
        .chain([format!("private void a{levels}(Long id) {CHANGE}\n")])
        .collect()
}

#[test]
fn many_requests_that_share_doubling_helpers_behind_a_lock_are_quick() {
    let request = |at: usize| format!("public void r{at}(Long id) {{ lock.lock(); a0(id); }}\n");
    let members: String = (0..300).map(request).chain([doubling(16)]).collect();
    let (rows, seconds) = seconds_for("many-behind-a-lock", &members);
    assert_eq!(rows.len(), 0);
    assert!(seconds < 5.0, "{seconds} s");
}

#[test]
fn a_value_that_doubles_at_every_step_is_given_up_on() {
    let list = "List<Object> known = new ArrayList<>(); known.add(id);";
    let steps = "x = ((Map<Object, Object>) x).get(x); ".repeat(40);
    let after = "Meter m = meters.findById(id).orElseThrow(); m.coins = (Integer) x + m.coins; meters.save(m);";
    let members = format!("public void walk(Long id, Object x) {{ {list} {steps} {after} }}");
    let (rows, seconds) = seconds_for("doubling-value", &members);
    assert_eq!(rows.len(), 1);
    assert!(seconds < 5.0, "{seconds} s");
}

#[test]
fn long_branches_and_long_chains_of_calls_are_quick() {
    let branches = "if (more) { x = x + 1; } ".repeat(40);
    let read = "Meter m = meters.findById(id).orElseThrow(); int x = m.coins;";
    let branching =
        format!("public void branches(Long id, boolean more) {{ {read} {branches} m.coins = x; meters.save(m); }}\n");
    let link = |at: usize| format!("private void c{at}(Long id) {{ c{}(id); }}\n", at + 1);
    let chain: String = (0..200).map(link).collect();
    let members =
        format!("{branching}public void chain(Long id) {{ c0(id); }}\n{chain}private void c200(Long id) {CHANGE}\n");
    let (_, seconds) = seconds_for("branches-and-chains", &members);
    assert!(seconds < 5.0, "{seconds} s");
}
