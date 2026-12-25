use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const REPORTED: &str = "// reported";

fn run(command: &mut Command) {
    let done = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(done.status.success(), "{command:?}\n{}", String::from_utf8_lossy(&done.stderr));
}

fn sources(folder: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(folder);
    let files = walkdir::WalkDir::new(root).into_iter().filter_map(Result::ok).map(walkdir::DirEntry::into_path);
    let mut found: Vec<PathBuf> = files.filter(|file| file.extension().is_some_and(|end| end == "java")).collect();
    found.sort();
    found
}

fn stubs() -> Vec<PathBuf> {
    let own = sources("lost_update_paths/stubs");
    let class = |file: &Path| file.to_string_lossy().split("/stubs/").last().map(str::to_string);
    let replaced: Vec<_> = own.iter().map(|file| class(file)).collect();
    let shared = sources("lost_update/stubs").into_iter().filter(|file| !replaced.contains(&class(file)));
    shared.chain(own).collect()
}

fn rows(package: &str, url: &str) -> Vec<Value> {
    rows_with(package, package, &[("application.properties", &format!("spring.datasource.url={url}"))])
}

fn rows_with(name: &str, package: &str, settings: &[(&str, &str)]) -> Vec<Value> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-lost-update-paths").join(name);
    let _ = std::fs::remove_dir_all(&root);
    let (stubs, cases, resources) = (root.join("stubs"), root.join("cases"), root.join("resources"));
    std::fs::create_dir_all(&resources).expect("work folder");
    run(Command::new("javac").args(["-proc:none", "-d"]).arg(&stubs).args(self::stubs()));
    let of_package = sources(&format!("lost_update_paths/cases/{package}"));
    run(Command::new("javac").args(["-g", "-proc:none", "-cp"]).arg(&stubs).arg("-d").arg(&cases).args(of_package));
    for (file, text) in settings {
        std::fs::write(resources.join(file), text).expect("settings");
    }
    let (input, output) = (root.join("input.txt"), root.join("effects.json"));
    let folders = [("main", &cases), ("classpath", &stubs), ("resources", &resources)];
    let lines: String = folders.iter().map(|(kind, folder)| format!("{kind} {}\n", folder.display())).collect();
    std::fs::write(&input, lines).expect("input");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    run(engine.args(["effects", "--input"]).arg(&input).arg("--output").arg(&output));
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    report["violations"].as_array().expect("rows").clone()
}

fn reported(package: &str, url: &str) -> Vec<(String, u64)> {
    let rows = rows(package, url).into_iter().filter(|row| row["rule"] == "LostUpdate");
    let place = |row: Value| (row["fileName"].as_str().unwrap_or("").to_string(), row["line"].as_u64().unwrap_or(0));
    let mut found: Vec<(String, u64)> = rows.map(place).collect();
    found.sort();
    found
}

fn marked(package: &str) -> Vec<(String, u64)> {
    let mut found = Vec::new();
    for source in sources(&format!("lost_update_paths/cases/{package}")) {
        let text = std::fs::read_to_string(&source).expect("case");
        let name = source.file_name().expect("name").to_string_lossy().into_owned();
        let lines = text.lines().zip(1..).filter(|(line, _)| line.ends_with(REPORTED));
        found.extend(lines.map(|(_, at)| (name.clone(), at)));
    }
    found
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
