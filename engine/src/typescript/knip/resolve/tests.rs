use super::{Found, Resolver, sanitized};
use serde_json::{Value, json};
use std::path::PathBuf;

fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    crate::typescript::knip::forget();
    let dir = std::env::temp_dir().join(format!("knip-resolve-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    dir.canonicalize().expect("real path")
}

/// What each name written in `src/index.ts` stands for: a workspace-relative file, or the kind of answer.
fn found(name: &str, manifest: &Value, files: &[(&str, &str)], names: &[&str]) -> Vec<String> {
    let dir = workspace(name, files);
    let resolver = Resolver::new(&dir.to_string_lossy(), manifest).expect("a resolver");
    let answers = names
        .iter()
        .map(|name| match resolver.resolve(name, &dir.join("src/index.ts")) {
            Found::File(file) => file.strip_prefix(&dir).unwrap_or(&file).display().to_string(),
            Found::Package(file) => format!("package {}", file.strip_prefix(&dir).unwrap_or(&file).display()),
            other => format!("{other:?}"),
        });
    let answers = answers.collect();
    std::fs::remove_dir_all(&dir).expect("clean");
    answers
}

#[test]
fn a_specifier_is_cut_as_knip_cuts_it() {
    let cases = [
        ("./b?raw", "./b"),
        ("./b#part", "./b"),
        ("#own", "#own"),
        ("#own#part", "#own"),
        ("!!raw!./b", "raw"),
        ("-./b", "./b"),
        ("css:./b", "css"),
        ("./a:b", "./a:b"),
        ("node:fs", "node:fs"),
        ("virtual:x?y", "virtual:x?y"),
        ("/abs?x", "/abs?x"),
        ("?x", ""),
    ];
    for (specifier, wanted) in cases {
        assert_eq!(sanitized(specifier), wanted, "{specifier}");
    }
}

#[test]
fn files_packages_builtins_and_misses_are_told_apart() {
    let files = [
        ("src/b.ts", ""),
        ("node_modules/left/package.json", r#"{"name":"left","main":"i.js"}"#),
        ("node_modules/left/i.js", ""),
        ("src/folder/x.ts", ""),
    ];
    let names = ["./b", "left", "node:fs", "fs", "right", "./folder"];
    let wanted = [
        "src/b.ts",
        "package node_modules/left/i.js",
        "Builtin",
        "Builtin",
        "Nothing",
        "src/folder",
    ];
    assert_eq!(found("kinds", &json!({}), &files, &names), wanted);
}

#[test]
fn names_of_the_own_manifest_maps_are_unsure() {
    let manifest = json!({ "name": "own", "exports": { ".": "./src/index.ts" }, "imports": { "#a": "./src/b.ts" } });
    let files = [("src/b.ts", "")];
    assert_eq!(
        found("own", &manifest, &files, &["own/deep", "#b"]),
        ["Unsure", "Unsure"]
    );
    assert_eq!(
        found("unmapped", &json!({ "name": "own" }), &files, &["own/deep", "#b"]),
        ["Nothing", "Nothing"]
    );
}

// `paths` match in the order they are written, without the text after the `*`, and an exact key matches only itself.
#[test]
fn the_paths_of_the_tsconfig_map_names() {
    let paths =
        r#"{"compilerOptions":{"paths":{"@/*/x":["./src/*"],"lib":["./src/b.ts"],"~/*":["./no/*","./src/*"]}}}"#;
    let files = [("tsconfig.json", paths), ("src/b.ts", ""), ("src/d.ts", "")];
    let wanted = ["src/b.ts", "src/b.ts", "Nothing", "src/d.ts"];
    assert_eq!(
        found("paths", &json!({}), &files, &["@/b", "lib", "lib/d", "~/d"]),
        wanted
    );
}

// With a tsconfig.json, a JavaScript file outside or inside `src` stands for the source of the same name there.
#[test]
fn a_javascript_file_stands_for_its_source() {
    let files = [
        ("tsconfig.json", r#"{"compilerOptions":{}}"#),
        ("src/c.mjs", ""),
        ("src/c.js", ""),
    ];
    assert_eq!(found("sources", &json!({}), &files, &["./c.mjs"]), ["src/c.js"]);
    assert_eq!(
        found("no-sources", &json!({}), &files[1..], &["./c.mjs"]),
        ["src/c.mjs"]
    );
}

// A folder beside the workspace whose name is as long as `<workspace>/src` holds no source of it.
#[test]
fn a_file_of_another_workspace_stands_for_itself() {
    let dir = workspace(
        "beside",
        &[
            ("ui/tsconfig.json", "{}"),
            ("ui/src/util.ts", ""),
            ("shared/util.js", ""),
        ],
    );
    let resolver = Resolver::new(&dir.join("ui").to_string_lossy(), &json!({})).expect("a resolver");
    let found = resolver.resolve("../../shared/util.js", &dir.join("ui/src/index.ts"));
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(found, Found::File(dir.join("shared/util.js")));
}

#[test]
fn a_tsconfig_that_may_map_output_folders_goes_back() {
    for (index, text) in [
        r#"{"compilerOptions":{"outDir":"dist"}}"#,
        r#"{"extends":"./base.json"}"#,
        "",
    ]
    .iter()
    .enumerate()
    {
        let dir = workspace(&format!("output-{index}"), &[("tsconfig.json", text)]);
        let refused = Resolver::new(&dir.to_string_lossy(), &json!({})).err();
        std::fs::remove_dir_all(&dir).expect("clean");
        assert_eq!(
            refused,
            Some(vec!["tsconfig that may map output folders to sources".to_string()]),
            "{text}"
        );
    }
}
