mod config;
mod imports;
mod published;
mod unused;

use super::{Manifest, issues_in};
use crate::typescript::knip::unused_files::analysed;
use serde_json::{Value, json};
use std::path::PathBuf;

pub(super) fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    crate::typescript::knip::forget();
    let dir = std::env::temp_dir().join(format!("knip-dependencies-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    std::fs::create_dir_all(dir.join(".git")).expect("git");
    dir
}

pub(super) fn answer(name: &str, config: &Value, files: &[(&str, &str)]) -> Value {
    let dir = workspace(name, files);
    let read = Manifest::read(&dir).and_then(|_| issues_in(&dir, &analysed(&dir, config, &json!({}))?, config));
    let found = read.map_or_else(
        |reasons| json!({ "handBack": reasons }),
        |issues| json!({ "issues": issues }),
    );
    std::fs::remove_dir_all(&dir).expect("clean");
    found
}

/// The issues as `file kind name:line:col:pos` lines, in the order of the answer.
pub(super) fn issues(name: &str, config: &Value, files: &[(&str, &str)]) -> Vec<String> {
    let found = answer(name, config, files);
    let rows = found["issues"].as_array().unwrap_or_else(|| panic!("{found}"));
    rows.iter()
        .flat_map(|row| {
            let kinds = row.as_object().expect("row").iter().filter(|(kind, _)| *kind != "file");
            kinds.flat_map(move |(kind, items)| {
                items.as_array().into_iter().flatten().map(move |item| {
                    let place = match item["line"].as_u64() {
                        Some(line) => format!(":{line}:{}:{}", item["col"], item["pos"]),
                        None => String::new(),
                    };
                    format!(
                        "{} {kind} {}{place}",
                        row["file"].as_str().expect("file"),
                        item["name"].as_str().expect("name")
                    )
                })
            })
        })
        .collect()
}

pub(super) fn hand_back(name: &str, config: &Value, files: &[(&str, &str)]) -> String {
    let found = answer(name, config, files);
    found["handBack"][0]
        .as_str()
        .unwrap_or_else(|| panic!("{found}"))
        .to_string()
}

pub(super) fn none() -> Value {
    json!({})
}
