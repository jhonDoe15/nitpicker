use super::table::{Enabler, plugins};
use super::workspace_plugins;
use serde_json::{Value, json};
use std::path::PathBuf;

fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    crate::typescript::knip::forget();
    let dir = std::env::temp_dir().join(format!("knip-plugins-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    dir
}

fn answer(name: &str, files: &[(&str, &str)], config: &Value) -> Value {
    let dir = workspace(name, files);
    let answer = workspace_plugins(&dir, config, &json!({}), false);
    std::fs::remove_dir_all(&dir).expect("clean");
    answer
}

fn plugin<'a>(answer: &'a Value, name: &str) -> &'a Value {
    answer["plugins"]
        .as_array()
        .expect("plugins")
        .iter()
        .find(|plugin| plugin["name"] == name)
        .expect(name)
}

fn specifiers(plugin: &Value) -> Vec<String> {
    plugin["inputs"]
        .as_array()
        .expect("inputs")
        .iter()
        .map(|input| {
            let production = if input["production"] == true { "!" } else { "" };
            format!(
                "{}:{}{production}",
                input["type"].as_str().expect("type"),
                input["specifier"].as_str().expect("id")
            )
        })
        .collect()
}

#[test]
fn every_regex_enabler_compiles() {
    for plugin in plugins() {
        for enabler in &plugin.enablers {
            if let Enabler::Pattern { regex, .. } = enabler {
                assert!(regex::Regex::new(regex).is_ok(), "{}: {regex}", plugin.name);
            }
        }
    }
}

#[test]
fn node_is_always_enabled_and_adds_its_tests_for_test_scripts() {
    let plain = answer(
        "node",
        &[("package.json", r#"{"scripts":{"start":"node server.js"}}"#)],
        &json!({}),
    );
    assert_eq!(plain["enabled"], json!(["node"]));
    assert_eq!(
        specifiers(plugin(&plain, "node")),
        ["entry:server.js", "entry:server.js!"]
    );
    assert_eq!(plain["pending"], json!([]));
    assert_eq!(
        specifiers(&plain["scripts"]),
        ["binary:node", "deferResolveEntry:server.js"]
    );
    let tests = answer(
        "node-test",
        &[("package.json", r#"{"scripts":{"test":"node --test"}}"#)],
        &json!({}),
    );
    assert_eq!(tests["pending"], json!([]));
    let of = |answer: &Value| specifiers(plugin(answer, "node"));
    assert!(of(&tests).contains(&"entry:**/test/**/*.{cjs,mjs,js,cts,mts,ts}".to_string()));
    let timeout = r#"{"scripts":{"test":"node run.js --testTimeout 5"}}"#;
    let other = answer("node-timeout", &[("package.json", timeout)], &json!({}));
    assert!(!of(&other).iter().any(|input| input.contains("*")));
}

#[test]
fn a_config_file_replaces_the_plugin_patterns() {
    let manifest = r#"{"devDependencies":{"vitest":"1"}}"#;
    let bare = answer("vitest-bare", &[("package.json", manifest)], &json!({}));
    assert_eq!(bare["enabled"], json!(["node", "vite", "vitest"]));
    let pattern = "entry:**/*.{bench,test,test-d,spec,spec-d}.?(c|m)[jt]s?(x)".to_string();
    assert!(specifiers(plugin(&bare, "vitest")).contains(&pattern));
    let configured = answer(
        "vitest-config",
        &[("package.json", manifest), ("vitest.config.ts", "")],
        &json!({}),
    );
    let vitest = plugin(&configured, "vitest");
    assert_eq!(specifiers(vitest), ["entry:vitest.config.ts"]);
    assert_eq!(vitest["pending"], json!(["value of vitest.config.ts"]));
}

#[test]
fn a_manifest_key_is_read_but_keeps_the_plugin_patterns() {
    let manifest = r#"{"devDependencies":{"jest":"1"},"jest":{"preset":"x"}}"#;
    let jest = answer("jest", &[("package.json", manifest)], &json!({}));
    let jest = plugin(&jest, "jest");
    assert_eq!(jest["pending"], json!(["package.json#jest"]));
    assert!(specifiers(jest).contains(&"entry:**/__mocks__/**/*.[jt]s?(x)".to_string()));
}

#[test]
fn the_knip_config_turns_plugins_off_and_replaces_entries() {
    let manifest = r#"{"devDependencies":{"@sentry/node":"1"}}"#;
    let config = json!({ "node": false, "sentry": { "entry": ["sentry/*.ts"] }, "prettier": true, "jest": "" });
    let configured = answer("config", &[("package.json", manifest)], &config);
    assert_eq!(configured["enabled"], json!(["jest", "prettier", "sentry"]));
    assert_eq!(specifiers(plugin(&configured, "sentry")), ["entry:sentry/*.ts"]);
}

#[test]
fn custom_checks_read_files_and_the_manifest() {
    let manifest = r#"{"name":"@acme/eslint-config","packageManager":"pnpm@9"}"#;
    let files = [("package.json", manifest), (".github/workflows/ci.yml", "")];
    let enabled = answer("custom", &files, &json!({}))["enabled"].clone();
    assert_eq!(enabled, json!(["eslint", "github-actions", "node", "pnpm"]));
}

#[test]
fn unreadable_manifests_and_undecided_plugins_are_pending() {
    let broken = answer("broken", &[("package.json", "{bad")], &json!({}));
    assert_eq!(broken["pending"], json!(["package.json unreadable"]));
    let bun = answer(
        "bun",
        &[("package.json", r#"{"scripts":{"test":"bun test"}}"#)],
        &json!({}),
    );
    assert_eq!(bun["undecided"], json!(["bun"]));
    assert_eq!(bun["pending"], json!(["undecided plugins"]));
    let shell = answer(
        "shell",
        &[("package.json", r#"{"scripts":{"a":"cat <(x)","b":"tsc -p x"}}"#)],
        &json!({}),
    );
    assert_eq!(shell["pending"], json!(["scripts"]));
    assert_eq!(shell["scripts"]["pending"], json!(["a"]));
}
