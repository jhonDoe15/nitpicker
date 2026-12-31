use super::{Host, read};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    crate::typescript::knip::forget();
    let dir = std::env::temp_dir().join(format!("knip-installed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    dir
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

// getMetaDataFromPackageJson: a string `bin` is named after the package without its scope, an object `bin` by its keys,
// and every binary maps to its package and back.
#[test]
fn binaries_map_to_packages_and_back() {
    let files = [
        ("node_modules/tool/package.json", r#"{"bin":"cli.js"}"#),
        (
            "node_modules/@s/multi/package.json",
            r#"{"bin":{"one":"a.js","two":"b.js"}}"#,
        ),
        ("node_modules/@s/single/package.json", r#"{"bin":"x.js"}"#),
    ];
    let dir = workspace("bin", &files);
    let found = read(&dir, &names(&["tool", "@s/multi", "@s/single", "missing"])).expect("read");
    std::fs::remove_dir_all(&dir).expect("clean");
    let of = |key: &str| found.binaries[key].iter().cloned().collect::<Vec<_>>();
    assert_eq!(of("tool"), ["tool"]);
    assert_eq!(of("@s/multi"), ["one", "two"]);
    assert_eq!(of("two"), ["@s/multi"]);
    assert_eq!(of("single"), ["@s/single"]);
    assert_eq!(of("@s/single"), ["single"]);
    assert!(!found.binaries.contains_key("missing"));
}

#[test]
fn peers_become_host_dependencies() {
    let manifest =
        r#"{"peerDependencies":{"react":"*","react-dom":"*"},"peerDependenciesMeta":{"react-dom":{"optional":true}}}"#;
    let dir = workspace("host", &[("node_modules/ui/package.json", manifest)]);
    let found = read(&dir, &names(&["ui"])).expect("read");
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(
        found.hosts["react"],
        [Host {
            name: "ui".into(),
            peer_optional: false
        }]
    );
    assert_eq!(
        found.hosts["react-dom"],
        [Host {
            name: "ui".into(),
            peer_optional: true
        }]
    );
}

// Only a package other than `@types/*` with `types` or `typings` set bundles its types.
#[test]
fn bundled_types_need_a_types_field_outside_definitely_typed() {
    let files = [
        ("node_modules/a/package.json", r#"{"types":"index.d.ts"}"#),
        ("node_modules/b/package.json", r#"{"typings":"index.d.ts"}"#),
        ("node_modules/c/package.json", r#"{"types":""}"#),
        ("node_modules/@types/d/package.json", r#"{"types":"index.d.ts"}"#),
    ];
    let dir = workspace("types", &files);
    let found = read(&dir, &names(&["a", "b", "c", "@types/d"])).expect("read");
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(found.typed.into_iter().collect::<Vec<_>>(), ["a", "b"]);
}

// A package of the monorepo root above the workspace counts when the workspace has no copy of its own.
#[test]
fn the_monorepo_root_supplies_missing_packages() {
    let files = [
        ("package.json", r#"{"workspaces":["app"]}"#),
        ("node_modules/shared/package.json", r#"{"bin":"s.js"}"#),
        ("app/package.json", r#"{"dependencies":{"shared":"1"}}"#),
    ];
    let dir = workspace("root", &files);
    let found = read(&dir.join("app"), &names(&["shared"])).expect("read");
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(found.binaries["shared"], BTreeSet::from(["shared".to_string()]));
}

#[test]
fn odd_manifest_fields_hand_the_workspace_back() {
    let dir = workspace("odd", &[("node_modules/a/package.json", r#"{"bin":["x.js"]}"#)]);
    let found = read(&dir, &names(&["a"]));
    std::fs::remove_dir_all(&dir).expect("clean");
    assert!(found.expect_err("hand back").starts_with("bin of a"));
}
