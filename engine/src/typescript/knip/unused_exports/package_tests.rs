use super::imports::Package;
use crate::typescript::knip::unused_files::analysed;
use serde_json::{Value, json};
use std::path::Path;

/// knip's `imports.external` and `imports.unresolved` of every project file, in knip's order.
fn packages(dir: &Path, config: &Value) -> Value {
    let known = match analysed(dir, config, &json!({})) {
        Ok(known) => known,
        Err(reasons) => return json!({ "handBack": reasons }),
    };
    let files = known.facts.iter().map(|(path, found)| {
        let imports: Vec<Value> = found.packages.iter().map(import_of).collect();
        json!({ "file": path.to_string_lossy(), "imports": imports, "unclassified": found.unclassified })
    });
    json!({ "files": files.collect::<Vec<Value>>() })
}

fn import_of(item: &Package) -> Value {
    json!({
        "specifier": item.specifier, "identifier": item.identifier, "pos": item.pos, "line": item.line,
        "col": item.col, "isTypeOnly": item.type_only, "resolved": item.resolved,
    })
}

fn workspace(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    crate::typescript::knip::forget();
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
    (
        "tsconfig.json",
        r#"{"compilerOptions":{"module":"esnext","moduleResolution":"bundler"},"include":["src"]}"#,
    ),
    (
        "node_modules/lodash/package.json",
        r#"{"name":"lodash","main":"index.js"}"#,
    ),
    ("node_modules/lodash/index.js", "module.exports = {};\n"),
];

fn imports_of(name: &str, source: &str) -> Vec<Value> {
    let mut files = INSTALLED.to_vec();
    files.push(("src/index.ts", source));
    let dir = workspace(name, &files);
    let found = packages(&dir, &json!({}));
    std::fs::remove_dir_all(&dir).expect("clean");
    let files = found["files"].as_array().cloned().unwrap_or_else(|| panic!("{found}"));
    files
        .iter()
        .flat_map(|file| file["imports"].as_array().cloned().unwrap_or_default())
        .collect()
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

// knip looks `#` names up in the manifest once more when its resolver finds nothing.
#[test]
fn a_name_of_the_own_import_map_goes_back() {
    let manifest = (
        "package.json",
        r##"{"name":"fixture","main":"src/index.ts","imports":{"#a":"./gone.js"}}"##,
    );
    let dir = workspace("own-imports", &[manifest, ("src/index.ts", "import '#internal';\n")]);
    let found = packages(&dir, &json!({}));
    std::fs::remove_dir_all(&dir).expect("clean");
    assert!(
        found["handBack"][0]
            .as_str()
            .is_some_and(|reason| reason.contains("own map")),
        "{found}"
    );
}

fn unclassified_of(name: &str, source: &str) -> Value {
    let mut files = INSTALLED.to_vec();
    files.push(("src/index.ts", source));
    let dir = workspace(name, &files);
    let found = packages(&dir, &json!({}));
    std::fs::remove_dir_all(&dir).expect("clean");
    found["files"][0]["unclassified"].clone()
}

// knip adds one more entry for each export of an imported package name, which goes back; it
// reads require(`x`) as require('x').
#[test]
fn exports_of_imported_names_go_back() {
    let exported = unclassified_of("exported", "import { a } from 'lodash';\nexport { a };\n");
    assert_eq!(exported, json!(["an export of an imported package binding"]));
    let template = imports_of("template", "const x = require(`lodash`);\n");
    let found: Vec<String> = template.iter().map(brief).collect();
    assert_eq!(
        found,
        ["1:19:18 \"lodash\" \"default\"", "1:19:18 \"lodash\" \"default\""]
    );
    let dash: Vec<String> = imports_of("dash", "import '-lodash';\n").iter().map(brief).collect();
    assert_eq!(dash, ["1:8:7 \"-lodash\" \"__side-effects\""]);
}

#[test]
fn a_package_with_only_its_types_installed_is_missing() {
    let mut files = INSTALLED.to_vec();
    files.push((
        "node_modules/@types/only/package.json",
        r#"{"name":"@types/only","types":"index.d.ts"}"#,
    ));
    files.push(("node_modules/@types/only/index.d.ts", "export const a: number;\n"));
    files.push(("src/index.ts", "import { a } from 'only';\n"));
    let dir = workspace("only-types", &files);
    let found = packages(&dir, &json!({}));
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(found["files"][0]["imports"][0]["resolved"], json!(false));
}
