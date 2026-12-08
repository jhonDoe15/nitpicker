use super::load::strip_json_comments;
use crate::typescript::knip::workspace_plugins;
use serde_json::{Value, json};
use std::path::PathBuf;

fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("knip-configs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    dir
}

fn plugin(name: &str, files: &[(&str, &str)], plugin: &str) -> (Value, PathBuf) {
    let dir = workspace(name, files);
    let answer = workspace_plugins(&dir, &json!({}), false);
    let found = answer["plugins"].as_array().expect("plugins").iter().find(|p| p["name"] == plugin).cloned();
    std::fs::remove_dir_all(&dir).expect("clean");
    (found.expect(plugin), dir)
}

fn described(list: &Value) -> Vec<String> {
    let list = list.as_array().expect("list");
    list.iter()
        .map(|input| {
            let containing = input["containingFile"].as_str().unwrap_or("-");
            format!(
                "{}:{} ({containing})",
                input["type"].as_str().unwrap_or("?"),
                input["specifier"].as_str().unwrap_or("?")
            )
        })
        .collect()
}

#[test]
fn strips_comments_and_trailing_commas_like_the_npm_package() {
    assert_eq!(strip_json_comments("{\"a\": 1, // x\n \"b\": [1,2,],}"), "{\"a\": 1, \n \"b\": [1,2]}");
    assert_eq!(strip_json_comments("{\"a\": \"//not\" /* c */}"), "{\"a\": \"//not\" }");
    assert_eq!(strip_json_comments("[1, /* c */ ]"), "[1  ]");
    assert_eq!(strip_json_comments("{\"a\\\"//\": 1} // end"), "{\"a\\\"//\": 1} ");
}

#[test]
fn reads_a_tsconfig_with_comments() {
    let manifest = r#"{"devDependencies":{"typescript":"5"}}"#;
    let tsconfig = r#"{
      // base
      "extends": ["./base.json", "@tsconfig/node20"],
      "references": [{ "path": "./a" }, { "path": "./b/tsconfig.json" }],
      "compilerOptions": { "types": ["node"], "importHelpers": true, "jsxImportSource": "preact", },
    }"#;
    let (found, dir) = plugin("tsconfig", &[("package.json", manifest), ("tsconfig.json", tsconfig)], "typescript");
    assert_eq!(found["pending"], json!([]));
    let dir = super::absolute(&dir);
    assert_eq!(
        found["inputs"][0],
        json!({
            "type": "deferResolve", "specifier": "node", "isTypeOnly": true, "dir": dir, "containingFile": "tsconfig.json"
        })
    );
    assert_eq!(
        described(&found["inputs"]),
        [
            "deferResolve:node (tsconfig.json)",
            "deferResolve:tslib (tsconfig.json)",
            "dependency:preact (tsconfig.json)",
            "entry:tsconfig.json (-)"
        ]
    );
    assert_eq!(
        described(&found["configs"]),
        [
            "config:./base.json (tsconfig.json)",
            "config:@tsconfig/node20 (tsconfig.json)",
            "config:./b/tsconfig.json (tsconfig.json)"
        ]
    );
}

#[test]
fn reads_lint_staged_scripts_and_prettier_plugins_from_the_manifest() {
    let manifest = r#"{"devDependencies":{"lint-staged":"15","prettier":"3"},
      "lint-staged":{"*.ts":["eslint --fix","prettier -w"],"_skip":"tsc"},
      "prettier":{"plugins":["prettier-plugin-x"],"overrides":[{"options":{"plugins":["y"]}}]}}"#;
    let (lint, _) = plugin("staged", &[("package.json", manifest)], "lint-staged");
    assert_eq!(described(&lint["inputs"]), ["binary:eslint (package.json)", "binary:prettier (package.json)"]);
    let (prettier, _) = plugin("prettier", &[("package.json", manifest)], "prettier");
    assert_eq!(
        described(&prettier["inputs"]),
        ["dependency:prettier-plugin-x (package.json)", "dependency:y (package.json)"]
    );
}

#[test]
fn leaves_what_knip_reads_otherwise_to_knip() {
    let manifest = r#"{"devDependencies":{"typescript":"5","prettier":"3"}}"#;
    let tsconfig = r#"{"compilerOptions":{"plugins":[{"transform":"x"}]}}"#;
    let (found, _) = plugin("refused", &[("package.json", manifest), ("tsconfig.json", tsconfig)], "typescript");
    assert_eq!(found["pending"], json!(["config file tsconfig.json"]));
    let (broken, _) =
        plugin("broken", &[("package.json", manifest), ("tsconfig.json", "{\"a\": 1e400}")], "typescript");
    assert_eq!(broken["pending"], json!(["config file tsconfig.json"]));
    let (prettier, _) = plugin("prettierrc", &[("package.json", manifest), (".prettierrc.json", "{}")], "prettier");
    assert_eq!(prettier["pending"], json!(["config file .prettierrc.json"]));
}

#[test]
fn leaves_root_relative_and_filtered_configs_to_knip() {
    let manifest = r#"{"devDependencies":{"@biomejs/biome":"2","prettier":"3"}}"#;
    let biome = r#"{"extends":["//"]}"#;
    let (found, _) = plugin("biomeroot", &[("package.json", manifest), ("biome.json", biome)], "biome");
    assert_eq!(found["pending"], json!(["config file biome.json"]));
    let shared = r#""@co/cfg/base.json""#;
    let (prettier, _) = plugin("prettierid", &[("package.json", manifest), (".prettierrc.json", shared)], "prettier");
    assert_eq!(prettier["pending"], json!(["config file .prettierrc.json"]));
    let keyed = r#"{"devDependencies":{"prettier":"3"},"prettier":"@co/cfg/base.json"}"#;
    let (manifest_key, _) = plugin("prettierkey", &[("package.json", keyed)], "prettier");
    assert_eq!(described(&manifest_key["inputs"]), ["deferResolve:@co/cfg/base.json (package.json)"]);
}
