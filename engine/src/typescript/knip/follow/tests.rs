use crate::typescript::knip::workspace_plugins;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("knip-follow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).expect("git dir");
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    dir
}

fn answer(name: &str, files: &[(&str, &str)], config: &Value) -> Value {
    let dir = workspace(name, files);
    let answer = workspace_plugins(&dir, config, false);
    std::fs::remove_dir_all(&dir).expect("clean");
    answer
}

fn entries(answer: &Value) -> Vec<String> {
    let inputs = answer["inputs"].as_array().expect("inputs");
    let entries = inputs
        .iter()
        .filter(|input| input["type"] == "entry" && input["specifier"] != "server.js");
    let mut entries: Vec<String> = entries
        .map(|input| input["specifier"].as_str().expect("id").to_string())
        .collect();
    entries.sort();
    entries
}

const TYPESCRIPT: &str = r#"{"devDependencies":{"typescript":"5"},"scripts":{"build":"tsc -p tsconfig.build.json"}}"#;

#[test]
fn a_config_named_by_a_script_joins_its_plugin_and_what_it_extends_is_read_after() {
    let files = [
        ("package.json", TYPESCRIPT),
        ("tsconfig.json", r#"{"compilerOptions":{}}"#),
        ("tsconfig.build.json", r#"{"extends":"./base"}"#),
        ("base.json", r#"{"extends":"./missing.json"}"#),
    ];
    let answer = answer("chain", &files, &json!({}));
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(entries(&answer), ["base.json", "tsconfig.build.json", "tsconfig.json"]);
}

#[test]
fn a_gitignored_config_is_left_to_knip() {
    let files = [
        ("package.json", TYPESCRIPT),
        ("tsconfig.build.json", "{}"),
        (".gitignore", "tsconfig.*.json"),
    ];
    let answer = answer("ignored", &files, &json!({}));
    assert_eq!(answer["pending"], json!(["config file may be gitignored"]));
}

#[test]
fn a_config_outside_the_workspace_or_missing_is_dropped() {
    let files = [
        ("package.json", TYPESCRIPT),
        ("tsconfig.json", r#"{"extends":["../up.json","./nowhere.json"]}"#),
    ];
    let answer = answer("outside", &files, &json!({}));
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(entries(&answer), ["tsconfig.json"]);
}

#[test]
fn a_plugin_turned_off_makes_its_stored_configs_entries() {
    let files = [
        ("package.json", TYPESCRIPT),
        ("tsconfig.build.json", r#"{"extends":"./base.json"}"#),
    ];
    let answer = answer("off", &files, &json!({ "typescript": false }));
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(entries(&answer), ["tsconfig.build.json"]);
}

#[test]
fn package_names_end_when_listed_and_wait_for_knip_when_scoped_and_unlisted() {
    let manifest = r#"{"devDependencies":{"typescript":"5","@tsconfig/node20":"1"}}"#;
    let listed = [
        ("package.json", manifest),
        ("tsconfig.json", r#"{"extends":"@tsconfig/node20/tsconfig.json"}"#),
    ];
    assert_eq!(answer("listed", &listed, &json!({}))["pending"], json!([]));
    let unlisted = [
        ("package.json", manifest),
        ("tsconfig.json", r#"{"extends":"@company/tsconfig"}"#),
    ];
    assert_eq!(
        answer("unlisted", &unlisted, &json!({}))["pending"],
        json!(["config package that is not listed"])
    );
}

#[test]
fn an_unlisted_bare_name_that_is_a_local_file_is_read_unless_a_peer_may_cover_it() {
    let manifest = r#"{"devDependencies":{"typescript":"5","host":"1"},"scripts":{"t":"tsc -p tsconfig.base.json"}}"#;
    let local = [
        ("package.json", manifest),
        ("tsconfig.base.json", r#"{"extends":"./more.json"}"#),
        ("more.json", "{}"),
    ];
    let plain = answer("bare", &local, &json!({}));
    assert_eq!(plain["pending"], json!([]));
    assert_eq!(entries(&plain), ["more.json", "tsconfig.base.json"]);
    let host = r#"{"peerDependencies":{"tsconfig.base.json":"*"}}"#;
    let covered = [local[0], local[1], ("node_modules/host/package.json", host)];
    assert_eq!(
        answer("peer", &covered, &json!({}))["pending"],
        json!(["config package that a peer may cover"])
    );
}

#[test]
fn a_workspace_with_workspaces_leaves_stored_configs_to_knip() {
    let manifest = r#"{"workspaces":["packages/*"],"devDependencies":{"typescript":"5"}}"#;
    let files = [
        ("package.json", manifest),
        ("tsconfig.json", r#"{"extends":"./base.json"}"#),
        ("base.json", "{}"),
    ];
    let answer = answer("monorepo", &files, &json!({}));
    assert_eq!(
        answer["pending"],
        json!(["config files in a workspace with workspaces"])
    );
}

#[test]
fn gitignore_lines_convert_and_match_loosely() {
    let dir = workspace(
        "lines",
        &[(
            ".gitignore",
            "dist/\n!keep.json\n/root.json\n\\#hash\n# comment\n*.local",
        )],
    );
    let ignored = |file: &str| super::ignored::may_be_ignored(&dir, file);
    assert!(ignored("dist/a.json") && ignored("x/dist/a.json") && ignored("root.json") && ignored("#hash"));
    assert!(ignored("a/.b.local") && ignored("node_modules/x.json") && ignored(".git/x"));
    assert!(!ignored("x/root.json") && !ignored("keep.json") && !ignored("tsconfig.json"));
    std::fs::remove_dir_all(&dir).expect("clean");
}

#[test]
fn gitignores_above_and_below_the_workspace_count_with_knips_rewriting() {
    let root = workspace(
        "nested",
        &[
            (".gitignore", "/packages/app/gen.json\n/other.json\nshared.json"),
            ("packages/app/x", ""),
        ],
    );
    let dir = root.join("packages/app");
    std::fs::create_dir_all(dir.join("sub")).expect("sub");
    std::fs::write(dir.join("sub/.gitignore"), "local.json").expect("write");
    let ignored = |file: &str| super::ignored::may_be_ignored(Path::new(&dir), file);
    assert!(ignored("gen.json") && ignored("a/shared.json") && ignored("sub/x/local.json"));
    assert!(!ignored("other.json") && !ignored("local.json") && !ignored("x/gen.json"));
    std::fs::remove_dir_all(&root).expect("clean");
}

#[test]
fn builtins_inherited_keys_and_falsy_engines_follow_knips_lookups() {
    let manifest = r#"{"engines":{"local.json":""},"devDependencies":{"typescript":"5"},"scripts":{"a":"tsc -p os"}}"#;
    let builtin = [("package.json", manifest), ("os.json", "{}")];
    let pending = json!(["config name that may be a builtin or an inherited key"]);
    assert_eq!(answer("builtin", &builtin, &json!({}))["pending"], pending);
    let falsy = manifest.replace("tsc -p os", "tsc -p local.json");
    let engines = [("package.json", falsy.as_str()), ("local.json", "{}")];
    assert_eq!(entries(&answer("engines", &engines, &json!({}))), ["local.json"]);
}

#[test]
fn gitignore_lines_picomatch_normalizes_count_as_matching() {
    for line in [
        "./conf.json",
        "sub//conf.json",
        "sub/../conf.json",
        "\"conf.json\"",
        "conf.json|x",
    ] {
        let dir = workspace("odd", &[(".gitignore", line)]);
        assert!(super::ignored::may_be_ignored(&dir, "conf.json"), "{line}");
        std::fs::remove_dir_all(&dir).expect("clean");
    }
}
