#![allow(dead_code)]
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

pub fn write_tree(folder: &Path, files: &[(&str, &str)]) -> PathBuf {
    std::fs::create_dir_all(folder).expect("folder");
    let mut list = String::new();
    for (name, text) in files {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folders");
        std::fs::write(path, text).expect("file");
        list.push_str(name);
        list.push('\n');
    }
    let listed = folder.with_extension("list");
    std::fs::write(&listed, list).expect("list");
    listed
}

pub fn found(
    case: &str,
    base: &[(&str, &str)],
    head: &[(&str, &str)],
) -> Vec<(String, String, u64)> {
    found_with(case, &[], base, head)
}

pub fn found_with(
    case: &str,
    flags: &[&str],
    base: &[(&str, &str)],
    head: &[(&str, &str)],
) -> Vec<(String, String, u64)> {
    let root = std::env::temp_dir().join(format!(
        "nitpicker-migrations-{}-{}-{case}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    let base_list = write_tree(&root.join("base"), base);
    let head_list = write_tree(&root.join("head"), head);
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["migrations", "--root"])
        .arg(root.join("head"))
        .arg("--files")
        .arg(head_list)
        .arg("--base")
        .arg(root.join("base"))
        .arg("--base-files")
        .arg(base_list)
        .args(flags)
        .output()
        .expect("engine");
    std::fs::remove_dir_all(&root).expect("cleanup");
    let report: Value = serde_json::from_slice(&output.stdout).expect("report");
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let text = |key: &str| finding[key].as_str().expect("text").to_string();
            (
                text("rule"),
                text("file"),
                finding["line"].as_u64().expect("line"),
            )
        })
        .collect()
}

pub const POM: (&str, &str) = (
    "pom.xml",
    "<artifactId>postgresql</artifactId><groupId>org.postgresql</groupId>",
);
pub const ORDERS: (&str, &str) = (
    "db/migration/V1__orders.sql",
    "CREATE TABLE orders (\n  id bigint PRIMARY KEY,\n  status text\n);\n",
);

pub fn added(case: &str, sql: &str) -> Vec<(String, String, u64)> {
    let next = ("db/migration/V2__next.sql", sql);
    found(case, &[POM, ORDERS], &[POM, ORDERS, next])
}

pub fn not_null(line: u64) -> Vec<(String, String, u64)> {
    vec![(
        "migration-not-null".to_string(),
        "db/migration/V2__next.sql".to_string(),
        line,
    )]
}

pub fn changed(file: &str, line: u64) -> Vec<(String, String, u64)> {
    vec![("migration-changed".to_string(), file.to_string(), line)]
}
