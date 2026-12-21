use super::packages;
use serde_json::{Value, json};

fn workspace(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("knip-packages-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    std::fs::create_dir_all(dir.join(".git")).expect("git");
    dir
}

const INSTALLED: [(&str, &str); 4] = [
    ("package.json", r#"{"name":"fixture","main":"src/index.ts"}"#),
    ("tsconfig.json", r#"{"compilerOptions":{"module":"esnext","moduleResolution":"bundler"},"include":["src"]}"#),
    ("node_modules/lodash/package.json", r#"{"name":"lodash","main":"index.js"}"#),
    ("node_modules/lodash/index.js", "module.exports = {};\n"),
];

fn imports_of(name: &str, source: &str) -> Vec<Value> {
    let mut files = INSTALLED.to_vec();
    files.push(("src/index.ts", source));
    let dir = workspace(name, &files);
    let found = packages(&dir, &json!({}));
    std::fs::remove_dir_all(&dir).expect("clean");
    let files = found["files"].as_array().cloned().unwrap_or_else(|| panic!("{found}"));
    files.iter().flat_map(|file| file["imports"].as_array().cloned().unwrap_or_default()).collect()
}

fn brief(item: &Value) -> String {
    let ending = if item["isTypeOnly"] == true { " type" } else { "" };
    let found = if item["resolved"] == true { "" } else { " missing" };
    format!(
        "{}:{}:{} {} {}{ending}{found}",
        item["line"], item["col"], item["pos"], item["specifier"], item["identifier"]
    )
}

// Positions, identifiers and type-only flags are what knip 6.32.3 writes in `imports.external` and `.unresolved`;
// staticImports come first, then staticExports, then the walk.
#[test]
fn every_import_form_is_written_where_knip_writes_it() {
    let source = "import a from 'lodash';\nimport type { y } from 'missing-pkg';\nimport 'side-effect';\n\
export { z } from 'other-missing';\nconst r = require('lodash');\nimport('dyn-missing');\nexport * from 'star-missing';\n";
    let found: Vec<String> = imports_of("forms", source).iter().map(brief).collect();
    let wanted = [
        "1:15:14 \"lodash\" \"default\"",
        "2:24:47 \"missing-pkg\" \"y\" type missing",
        "3:8:69 \"side-effect\" \"__side-effects\" missing",
        "4:19:102 \"other-missing\" \"z\" missing",
        "7:15:185 \"star-missing\" \"*\" missing",
        "5:19:137 \"lodash\" \"default\"",
        "5:19:137 \"lodash\" \"default\"",
        "6:8:155 \"dyn-missing\" \"__side-effects\" missing",
    ];
    assert_eq!(found, wanted);
}

#[test]
fn builtins_and_virtual_modules_are_not_imports() {
    let source = "import 'node:fs';\nimport 'fs/promises';\nimport 'virtual:x';\nimport 'node:test';\n";
    assert_eq!(imports_of("builtin", source).len(), 0);
}

#[test]
fn names_the_resolver_does_not_settle_are_listed_apart() {
    let mut files = INSTALLED.to_vec();
    files.push(("src/index.ts", "import '#internal';\nimport 'lodash';\n"));
    let dir = workspace("unclassified", &files);
    let found = packages(&dir, &json!({}));
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(found["files"][0]["unclassified"], json!(["#internal"]));
}
