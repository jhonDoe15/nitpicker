//! A project with a folder of jobs, and which of its files the engine finds loaded.
#![allow(dead_code, reason = "each test target uses only some of these helpers")]
use serde_json::Value;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

pub const FOLDER: [&str; 7] = [
    "src/jobs/clean.ts",
    "src/jobs/mail.js",
    "src/jobs/types.d.ts",
    "src/jobs/report/index.ts",
    "src/jobs/report/part.ts",
    "src/jobs/report/deep/inner.ts",
    "src/other/lost.ts",
];
pub const DIRECT: [&str; 3] = ["src/jobs/clean.ts", "src/jobs/mail.js", "src/jobs/report/index.ts"];
pub const DEEP: [&str; 5] = [
    "src/jobs/clean.ts",
    "src/jobs/mail.js",
    "src/jobs/report/deep/inner.ts",
    "src/jobs/report/index.ts",
    "src/jobs/report/part.ts",
];
pub const NODE: &str = "import fs from 'node:fs';\nimport path from 'node:path';\n";
pub const COMMON: &str = "const fs = require('fs');\nconst path = require('path');\n";

pub fn loaded(files: &[(&str, &str)]) -> Vec<(String, Vec<String>)> {
    found("typescript-loaded-folders", "files", files)
}

/// What a command finds loaded, by the file that names it.
pub fn found(command_name: &str, field: &str, files: &[(&str, &str)]) -> Vec<(String, Vec<String>)> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("nitpicker-engine-loaded-{}-{run}", std::process::id()));
    let project = work.join("project");
    let blank = FOLDER.iter().map(|file| (*file, "export const value = 1;\n"));
    for (file, text) in blank.chain(files.iter().copied()) {
        let path = project.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).chain(FOLDER).collect();
    let (list, out) = (work.join("files.txt"), work.join("loaded.json"));
    std::fs::write(&list, names.join("\n")).expect("file list");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args([command_name, "--out"]).arg(&out);
    command.arg("--project").arg(&project).arg("--files").arg(&list);
    assert!(command.status().expect("engine runs").success());
    let answer: Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    let text = |value: &Value| value.as_str().expect("text").to_string();
    let rows = answer["loaded"].as_array().expect("rows").iter();
    rows.map(|row| {
        (
            text(&row["by"]),
            row[field].as_array().expect("files").iter().map(text).collect(),
        )
    })
    .collect()
}

pub fn by_main(files: &[(&str, &str)]) -> Vec<String> {
    loaded(files)
        .into_iter()
        .find(|(by, _)| by.starts_with("src/main"))
        .map_or_default(|(_, files)| files)
}

pub fn check(cases: &[(&str, &str)], head: &str, main: &str, expected: &[&str]) {
    for (form, code) in cases {
        assert_eq!(by_main(&[(main, &format!("{head}{code}\n"))]), expected, "{form}");
    }
}
