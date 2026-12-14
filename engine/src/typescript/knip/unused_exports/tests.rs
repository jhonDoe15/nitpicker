use super::unused_exports;
use serde_json::{Value, json};
use std::path::PathBuf;

fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("knip-unused-exports-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    std::fs::create_dir_all(dir.join(".git")).expect("git");
    dir
}

fn answer(name: &str, files: &[(&str, &str)], config: Value) -> Value {
    let dir = workspace(name, files);
    let answer = unused_exports(&dir, &config);
    std::fs::remove_dir_all(&dir).expect("clean");
    answer
}

/// The names reported per file and issue type, without positions.
fn names(name: &str, files: &[(&str, &str)], config: Value) -> Value {
    let found = answer(name, files, config);
    let Some(issues) = found["issues"].as_array() else { return found };
    let mut short = serde_json::Map::new();
    for entry in issues {
        let mut kinds = serde_json::Map::new();
        for kind in ["exports", "types", "duplicates"] {
            let list = entry[kind].as_array().cloned().unwrap_or_default();
            let named: Vec<Value> = list.iter().map(name_of).collect();
            if !named.is_empty() {
                kinds.insert(kind.to_string(), Value::Array(named));
            }
        }
        short.insert(entry["file"].as_str().unwrap_or_default().to_string(), Value::Object(kinds));
    }
    Value::Object(short)
}

fn name_of(item: &Value) -> Value {
    match item {
        Value::Array(spots) => {
            let joined: Vec<&str> = spots.iter().filter_map(|spot| spot["name"].as_str()).collect();
            Value::String(joined.join("|"))
        }
        other => other["name"].clone(),
    }
}

fn hand_back(name: &str, files: &[(&str, &str)], config: Value) -> String {
    let found = answer(name, files, config);
    found["handBack"][0].as_str().unwrap_or("none").to_string()
}

const MANIFEST: &str = r#"{"name":"fixture"}"#;

// analyze (graph/analyze.ts) skips the entry src/index.ts; isReferenced finds `a` imported and used, `b` is not.
#[test]
fn an_export_no_file_imports_is_unused() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import { a } from './a';\nconsole.log(a);\n"),
        ("src/a.ts", "export const a = 1;\nexport const b = 2;\n"),
    ];
    assert_eq!(names("plain", &files, json!({})), json!({ "src/a.ts": { "exports": ["b"] } }));
}

// The reporter writes knip's position: `pos` in UTF-16 units from the file start, `line` and `col` from 1.
#[test]
fn issues_carry_knip_positions() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import './a';\n"),
        ("src/a.ts", "// é\nexport function f() {}\n"),
    ];
    let found = answer("positions", &files, json!({}));
    let expected = json!({ "file": "src/a.ts", "exports": [{ "name": "f", "line": 2, "col": 17, "pos": 21 }],
        "types": [], "duplicates": [] });
    assert_eq!(found, json!({ "issues": [expected], "handBack": null }));
}

// getIssueType: type aliases, interfaces and enums are `types`.
#[test]
fn unused_types_are_types() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import './a';\n"),
        ("src/a.ts", "export type T = string;\nexport interface I { a: T }\nexport enum E { A }\n"),
    ];
    assert_eq!(names("types", &files, json!({})), json!({ "src/a.ts": { "types": ["T", "I", "E"] } }));
}

// walkDown follows `export { a } from`, `export * from` and an aliased re-export to the file that imports the name.
#[test]
fn re_exports_lead_to_the_importer() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import { a, b, c } from './barrel';\nconsole.log(a, b, c);\n"),
        ("src/barrel.ts", "export { a } from './a';\nexport * from './b';\nexport { x as c } from './c';\n"),
        ("src/a.ts", "export const a = 1;\nexport const a2 = 1;\n"),
        ("src/b.ts", "export const b = 1;\n"),
        ("src/c.ts", "export const x = 1;\n"),
    ];
    assert_eq!(names("barrel", &files, json!({})), json!({ "src/a.ts": { "exports": ["a2"] } }));
}

// A namespace import used by member (`ns.a`) references that member only; one used whole (`use(ns)`) makes
// hasStrictlyNsReferences true, which the default issue types (no nsExports) do not report.
#[test]
fn namespace_imports_reference_members_or_everything() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import * as ns from './a';\nimport * as all from './b';\nconsole.log(ns.a);\nuse(all);\n"),
        ("src/a.ts", "export const a = 1;\nexport const b = 2;\n"),
        ("src/b.ts", "export const c = 1;\n"),
    ];
    assert_eq!(names("namespace", &files, json!({})), json!({ "src/a.ts": { "exports": ["b"] } }));
}

// The entry's exports are skipped unless includeEntryExports is on.
#[test]
fn entry_exports_count_with_include_entry_exports() {
    let files = [("package.json", MANIFEST), ("src/index.ts", "export const x = 1;\n")];
    assert_eq!(names("entry", &files, json!({})), json!({}));
    let found = names("entry-included", &files, json!({ "includeEntryExports": true }));
    assert_eq!(found, json!({ "src/index.ts": { "exports": ["x"] } }));
}

const TAGGED: &str = "/** @public */\nexport const a = 1;\n/** @beta */\n// note
export const b = 2;\nexport const c = 3;\n";

// isAlwaysIgnored: @public, @beta and @alias exports are never reported.
#[test]
fn public_exports_are_not_reported() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import './a';\n"),
        ("src/a.ts", TAGGED),
    ];
    assert_eq!(names("public", &files, json!({})), json!({ "src/a.ts": { "exports": ["c"] } }));
}

const USED_IN_USED: &str = "export interface Opts { a: number }\nexport const helper = () => 1;
export const run = (o: Opts) => o.a + helper();\nexport type T = Opts;\n";

// isReferencedInUsedExport: `Opts` is in the signature of the used `run`, so it is used too; refs from a type do
// not count, and a call in the same file is no import (`helper` stays unused without ignoreExportsUsedInFile).
#[test]
fn exports_used_by_used_exports_are_used() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import { run } from './a';\nrun();\n"),
        ("src/a.ts", USED_IN_USED),
    ];
    let expected = json!({ "src/a.ts": { "exports": ["helper"], "types": ["T"] } });
    assert_eq!(names("used-in-used", &files, json!({})), expected);
}

// handleExportNamed: `export const b = a` of a local export makes a duplicate group `a|b`.
#[test]
fn aliased_exports_are_duplicates() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import { a, b } from './a';\nconsole.log(a, b);\n"),
        ("src/a.ts", "export const a = 1;\nexport const b = a;\n"),
    ];
    assert_eq!(names("duplicates", &files, json!({})), json!({ "src/a.ts": { "duplicates": ["a|b"] } }));
}

// IssueCollector drops issues in files matching `ignore` and issue types whose rule is off.
#[test]
fn ignored_files_and_rules_that_are_off_report_nothing() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import './a';\nimport './b';\n"),
        ("src/a.ts", "export const a = 1;\n"),
        ("src/b.ts", "export type B = 1;\n"),
    ];
    let ignored = names("ignore", &files, json!({ "ignore": ["src/a.ts"] }));
    assert_eq!(ignored, json!({ "src/b.ts": { "types": ["B"] } }));
    let off = names("rules", &files, json!({ "rules": { "types": "off" } }));
    assert_eq!(off, json!({ "src/a.ts": { "exports": ["a"] } }));
}

// An opaque `import()` statement and a loader reference everything; `require` imports the default export.
#[test]
fn opaque_imports_and_require_reference_exports() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "lazy(() => import('./a'));\nimport('./b');\nconst c = require('./c');\nconsole.log(c);\n"),
        ("src/a.ts", "export const a = 1;\n"),
        ("src/b.ts", "export const b = 1;\n"),
        ("src/c.ts", "export default 1;\nexport const d = 1;\n"),
    ];
    assert_eq!(names("opaque", &files, json!({})), json!({ "src/c.ts": { "exports": ["d"] } }));
}

// Constructs the port does not follow hand the workspace back to knip.
#[test]
fn unported_constructs_hand_back() {
    let namespace = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import './a';\n"),
        ("src/a.ts", "export namespace N { export const x = 1; }\n"),
    ];
    assert!(hand_back("ns-decl", &namespace, json!({})).starts_with("an exported namespace"));
    let binding = [
        ("package.json", MANIFEST),
        ("src/index.ts", "const b = import('./b');\nconsole.log(b);\n"),
        ("src/b.ts", "export const b = 1;\n"),
    ];
    assert!(hand_back("import-binding", &binding, json!({})).starts_with("a binding of import()"));
    let plain = [("package.json", MANIFEST), ("src/index.ts", "export const x = 1;\n")];
    assert_eq!(hand_back("config", &plain, json!({ "tags": ["-x"] })), "config tags");
    let value = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import * as ns from './a';\nconst copy = ns;\nconsole.log(copy);\n"),
        ("src/a.ts", "export const a = 1;\n"),
    ];
    assert!(hand_back("ns-value", &value, json!({})).starts_with("namespace import ns used as a value"));
}

// analyze checks the members of a referenced enum unless the importer uses the enum whole; that is left to knip.
#[test]
fn referenced_enums_with_members_hand_back() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import { E } from './a';\nconsole.log(E.A);\n"),
        ("src/a.ts", "export enum E { A, B }\n"),
    ];
    assert!(hand_back("enum", &files, json!({})).starts_with("members of enum E"));
    let whole = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import { E } from './a';\nlet e: E;\nconsole.log(e);\n"),
        ("src/a.ts", "export enum E { A, B }\n"),
    ];
    assert_eq!(names("enum-whole", &whole, json!({})), json!({}));
}
