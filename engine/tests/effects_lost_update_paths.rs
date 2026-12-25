mod effects_cases;

use effects_cases::{Cases, places};
use serde_json::Value;

const RULE: &str = "LostUpdate";

fn cases<'a>(name: &'a str, package: &'a str) -> Cases<'a> {
    Cases { folder: "lost_update_paths", package, name }
}

fn rows(package: &str, url: &str) -> Vec<Value> {
    rows_with(package, package, &[("application.properties", &format!("spring.datasource.url={url}"))])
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
    let of = |rule: &str| rows.iter().filter(|row| row["rule"] == rule).cloned().collect::<Vec<_>>();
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
        rows.iter().filter(|row| row["rule"] == "LostUpdate" && row["reason"] != "none").count()
    };
    assert_eq!(inside("quarkus-strict", &[("application.properties", &level("serializable"))]), 0);
    assert_eq!(inside("quarkus", &[("application.properties", &level("read-committed"))]), 5);
    let strict = pool("TRANSACTION_SERIALIZABLE");
    assert_eq!(inside("xml-strict", &[("application.properties", url), ("beans.xml", &strict)]), 0);
    let plain = pool("TRANSACTION_READ_COMMITTED");
    assert_eq!(inside("xml", &[("application.properties", url), ("beans.xml", &plain)]), 5);
}
