use serde_json::Value;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn imports(edition: &str, files: &[(&str, &str)]) -> Vec<String> {
    imports_with(edition, "", &["src"], files)
}

fn imports_with(edition: &str, dependencies: &str, roots: &[&str], files: &[(&str, &str)]) -> Vec<String> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let project = std::env::temp_dir().join(format!("nitpicker-engine-rust-imports-{}-{run}", std::process::id()));
    let manifest = format!(
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"{edition}\"\n[dependencies]\nserde = \"1\"\n{dependencies}\n"
    );
    for (file, text) in files.iter().chain(&[("Cargo.toml", manifest.as_str())]) {
        let path = project.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    let out = command
        .current_dir(&project)
        .args(["rust", "--imports"])
        .args(roots)
        .output()
        .expect("engine runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    std::fs::remove_dir_all(&project).expect("clean up");
    let text = |value: &Value| {
        value
            .as_str()
            .unwrap_or_default()
            .trim_start_matches("src/")
            .to_string()
    };
    let mut found: Vec<String> = report["imports"]
        .as_array()
        .expect("imports")
        .iter()
        .filter(|edge| edge["from"] != edge["to"])
        .map(|edge| {
            let passed = if edge["reexport"] == true { " (pub)" } else { "" };
            format!(
                "{} -> {} {}{passed}",
                text(&edge["from"]),
                text(&edge["to"]),
                text(&edge["names"][0]["name"])
            )
        })
        .collect();
    found.sort();
    found
}

const CRATE: &[(&str, &str)] = &[
    ("src/lib.rs", "mod a;\nmod b;\n"),
    ("src/a/mod.rs", "pub mod deep;\npub use deep::Row;\n"),
    ("src/a/deep.rs", "pub struct Row;\npub fn load() {}\n"),
];

fn with_b(text: &str) -> Vec<String> {
    let files: Vec<(&str, &str)> = CRATE.iter().copied().chain([("src/b.rs", text)]).collect();
    let mut found = imports("2021", &files);
    found.retain(|edge| edge.starts_with("b.rs"));
    found
}

#[test]
fn follows_each_path_to_the_module_it_goes_through_without_following_reexports() {
    assert_eq!(with_b("use crate::a::Row;\n"), ["b.rs -> a/mod.rs Row"]);
    assert_eq!(with_b("use super::a::deep::Row;\n"), ["b.rs -> a/deep.rs Row"]);
    assert_eq!(with_b("pub(crate) use crate::a::*;\n"), ["b.rs -> a/mod.rs * (pub)"]);
    assert_eq!(
        with_b("use crate::a::{self, deep as inner};\n"),
        ["b.rs -> a/deep.rs deep", "b.rs -> a/mod.rs a"]
    );
}

#[test]
fn follows_paths_written_in_code_and_through_imported_names() {
    assert_eq!(
        with_b("fn f() { crate::a::deep::load(); }\n"),
        ["b.rs -> a/deep.rs load"]
    );
    assert_eq!(
        with_b("use crate::a;\nfn f() { a::deep::load(); }\n"),
        ["b.rs -> a/deep.rs load", "b.rs -> a/mod.rs a"]
    );
    assert_eq!(with_b("fn f(row: crate::a::Row) {}\n"), ["b.rs -> a/mod.rs Row"]);
}

#[test]
fn adds_no_edge_for_tests_unknown_paths_or_other_crates() {
    let silent = [
        "#[cfg(test)]\nmod tests { use crate::a::Row; }\n",
        "#[test]\nfn t() { crate::a::deep::load(); }\n",
        "#[cfg(test)]\nuse crate::a::Row;\n",
        "mod tests { #![cfg(test)] use crate::a::Row; }\n",
        "#![cfg(test)]\nuse crate::a::Row;\n",
        "use crate::a::gone::Row;\n",
        "use serde::de::Deserialize;\n",
        "fn f() { std::fs::read(\"a\"); Vec::<u8>::new(); }\n",
    ];
    for text in silent {
        assert_eq!(with_b(text), Vec::<String>::new(), "{text}");
    }
}

#[test]
fn marks_only_a_public_glob_of_a_module_as_passing_the_module_on() {
    assert_eq!(with_b("pub use crate::a::deep::*;\n"), ["b.rs -> a/deep.rs * (pub)"]);
    assert_eq!(
        with_b("pub use crate::a::deep::Row::*;\n"),
        ["b.rs -> a/deep.rs Row (pub)"]
    );
    assert_eq!(with_b("pub(self) use crate::a::deep::*;\n"), ["b.rs -> a/deep.rs *"]);
}

#[test]
fn keeps_the_edge_to_a_module_whose_names_a_macro_may_declare() {
    let files = [
        ("src/lib.rs", "mod a;\nmod b;\n"),
        ("src/a.rs", "lazy_static! {}\n"),
        ("src/b.rs", "use crate::a::TABLE;\n"),
    ];
    assert_eq!(imports("2021", &files), ["b.rs -> a.rs TABLE"]);
}

#[test]
fn follows_a_path_dependency_of_the_workspace() {
    let files = [
        ("src/lib.rs", "use other::inner::Row;\n"),
        ("other/Cargo.toml", "[package]\nname = \"other\"\nversion = \"0.1.0\"\n"),
        ("other/src/lib.rs", "pub mod inner;\n"),
        ("other/src/inner.rs", "pub struct Row;\n"),
    ];
    assert_eq!(
        imports_with("2021", "other = { path = \"other\" }", &["src", "other/src"], &files),
        ["lib.rs -> other/src/inner.rs Row"]
    );
}

#[test]
fn reads_a_2015_use_path_from_the_crate_root() {
    let files: Vec<(&str, &str)> = CRATE
        .iter()
        .copied()
        .chain([("src/b.rs", "use a::deep::Row;\n")])
        .collect();
    assert!(imports("2015", &files).contains(&"b.rs -> a/deep.rs Row".to_string()));
}
