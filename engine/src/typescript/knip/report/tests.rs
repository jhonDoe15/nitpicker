use super::reports;
use serde_json::{Value, json};
use std::path::PathBuf;

const MANIFEST: (&str, &str) = (
    "package.json",
    r#"{"name":"fixture","private":true,"main":"src/index.ts"}"#,
);

fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("knip-report-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [MANIFEST].iter().chain(files) {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    std::fs::create_dir_all(dir.join(".git")).expect("git");
    dir
}

fn answer(name: &str, configs: &[Value], files: &[(&str, &str)]) -> Value {
    let dir = workspace(name, files);
    let found = reports(&dir, configs);
    std::fs::remove_dir_all(&dir).expect("clean");
    found
}

/// The issues of one report as `file kind name` lines.
fn lines(report: &Value) -> Vec<String> {
    let mut found = Vec::new();
    for row in report["issues"].as_array().expect("issues") {
        let file = row["file"].as_str().expect("file");
        for (kind, items) in row.as_object().expect("row").iter().filter(|(kind, _)| *kind != "file") {
            let names = items
                .as_array()
                .expect("items")
                .iter()
                .map(|item| item["name"].as_str().expect("name"));
            found.extend(names.map(|name| format!("{file} {kind} {name}")));
        }
    }
    found
}

fn issues(name: &str, files: &[(&str, &str)]) -> Vec<String> {
    let config = json!({ "project": ["src/**/*.{js,mjs,cjs,jsx,ts,tsx,mts,cts}"] });
    let found = answer(name, &[config], files);
    assert!(found["handBack"].is_null(), "{name}: {found}");
    lines(&found["reports"][0])
}

fn reason(name: &str, config: Value, files: &[(&str, &str)]) -> String {
    let found = answer(name, &[config], files);
    found["handBack"][0]
        .as_str()
        .unwrap_or_else(|| panic!("{name}: {found}"))
        .to_string()
}

const B: &str = "export const b = 1;\n";

type Files<'a> = &'a [(&'a str, &'a str)];

// What knip 6.32.3 reports for each workspace, run on the same files.
#[test]
fn a_name_stands_for_the_file_knip_reads() {
    let mapped = r#"{"compilerOptions":{"paths":{"@/*":["./src/*"]}}}"#;
    let cases: [(&str, Files, &[&str]); 15] = [
        (
            "a query, a fragment and a loader are cut",
            &[
                (
                    "src/index.ts",
                    "import './b?raw';\nimport './c#y';\nimport '!!raw!./b';\nimport '-./d';\n",
                ),
                ("src/b.ts", B),
                ("src/c.ts", B),
                ("src/d.ts", B),
            ],
            &[
                "src/b.ts exports b",
                "src/c.ts exports b",
                "src/d.ts exports b",
                "src/index.ts unlisted raw",
            ],
        ),
        (
            "a jsconfig maps nothing",
            &[
                ("jsconfig.json", mapped),
                ("src/index.ts", "import '@/b';\n"),
                ("src/b.ts", B),
            ],
            &["src/b.ts files src/b.ts", "src/index.ts unresolved @/b"],
        ),
        (
            "module JavaScript needs no extension",
            &[
                ("src/index.ts", "import './c';\nimport './d';\nimport './e';\n"),
                ("src/c.mjs", B),
                ("src/d.cjs", ""),
                ("src/e/index.mjs", B),
            ],
            &["src/c.mjs exports b", "src/e/index.mjs exports b"],
        ),
        (
            "JavaScript comes before TypeScript",
            &[
                ("src/index.ts", "import './p';\nimport './q';\n"),
                ("src/p.js", B),
                ("src/p.ts", B),
                ("src/q.jsx", B),
                ("src/q.tsx", B),
            ],
            &[
                "src/p.js exports b",
                "src/p.ts files src/p.ts",
                "src/q.jsx exports b",
                "src/q.tsx files src/q.tsx",
            ],
        ),
        (
            "a .js name stands for no .jsx file",
            &[("src/index.ts", "import './t.js';\n"), ("src/t.jsx", B)],
            &["src/index.ts unresolved ./t.js", "src/t.jsx files src/t.jsx"],
        ),
        (
            "a .jsx name stands for no .ts file",
            &[("src/index.ts", "import './r.jsx';\n"), ("src/r.ts", B)],
            &["src/index.ts unresolved ./r.jsx", "src/r.ts files src/r.ts"],
        ),
        (
            "a .js name is that file when both are there",
            &[("src/index.ts", "import './c.js';\n"), ("src/c.js", B), ("src/c.ts", B)],
            &["src/c.js exports b", "src/c.ts files src/c.ts"],
        ),
        (
            "the base folder of a jsconfig is not searched",
            &[
                ("jsconfig.json", r#"{"compilerOptions":{"baseUrl":"./src"}}"#),
                ("src/index.ts", "import 'b';\n"),
                ("src/b.ts", B),
            ],
            &["src/b.ts files src/b.ts", "src/index.ts unlisted b"],
        ),
        (
            "a file with only an ending for a name is no script",
            &[("src/index.ts", "import './b';\n"), ("src/b.ts", B), ("src/.ts", B)],
            &["src/b.ts exports b"],
        ),
        (
            "the source of a JavaScript file is found by the length of the folder name",
            &[
                ("tsconfig.json", "{}"),
                ("src/index.ts", "import '../日本語/a.js';\n"),
                ("日本語/a.js", ""),
                ("src/a.ts", B),
            ],
            &["src/a.ts exports b"],
        ),
        (
            "the paths of the root tsconfig hold below another tsconfig",
            &[
                ("tsconfig.json", mapped),
                ("src/index.ts", "import './deep/a';\n"),
                ("src/deep/tsconfig.json", "{}"),
                ("src/deep/a.ts", "import '@/x';\n"),
                ("src/x.ts", "export const x = 1;\n"),
            ],
            &["src/x.ts exports x"],
        ),
        (
            "a folder without an index is still found",
            &[("src/index.ts", "import './utils';\n"), ("src/utils/x.ts", B)],
            &["src/utils/x.ts files src/utils/x.ts"],
        ),
        (
            "an empty name is no import",
            &[
                ("src/index.ts", "import '?x';\nimport '#';\nimport './b.ts?';\n"),
                ("src/b.ts", B),
            ],
            &["src/b.ts exports b", "src/index.ts unresolved #"],
        ),
        (
            "import() in a type is a use of the file, not of the name",
            &[
                ("src/index.ts", "type T = import('./b').X;\n"),
                ("src/b.ts", "export type X = 1;\nexport type Y = 1;\n"),
            ],
            &["src/b.ts types X", "src/b.ts types Y"],
        ),
        (
            "import() in a type of a file outside the project is not read",
            &[
                ("src/index.ts", "import '../lib/a';\n"),
                ("lib/a.ts", "type T = import('../src/b').X;\n"),
                ("src/b.ts", B),
            ],
            &["src/b.ts files src/b.ts"],
        ),
    ];
    for (index, (what, files, wanted)) in cases.into_iter().enumerate() {
        assert_eq!(issues(&format!("name-{index}"), files), wanted, "{what}");
    }
}

#[test]
fn every_config_gets_its_own_report() {
    let files = [("src/index.ts", "export const a = 1;\n"), ("src/c.ts", B)];
    let configs = [
        json!({}),
        json!({ "includeEntryExports": true, "rules": { "files": "off" } }),
    ];
    let found = answer("configs", &configs, &files);
    assert_eq!(lines(&found["reports"][0]), ["src/c.ts files src/c.ts"]);
    assert_eq!(lines(&found["reports"][1]), ["src/index.ts exports a"]);
}

#[test]
fn one_config_that_goes_back_takes_the_others_with_it() {
    let configs = [json!({}), json!({ "tags": ["-internal"] })];
    let found = answer("one-back", &configs, &[("src/index.ts", "")]);
    assert_eq!(found, json!({ "handBack": ["config tags"] }));
}

// knip keeps one set of tags for all names of a declaration, so the `@public` of the type also hides `b` there, a
// proven upstream bug that this port does not copy.
#[test]
fn a_tag_of_one_name_does_not_hide_its_neighbour() {
    let source = "/** @foo */ export const a = 1, b = 2;\n/** @public */ export type a = 1;\n";
    let files = [("src/index.ts", "import './lib';\n"), ("src/lib.ts", source)];
    assert!(issues("tags", &files).contains(&"src/lib.ts exports b".to_string()));
}

#[test]
fn settings_this_port_does_not_read_go_back() {
    let entry = [("src/index.ts", "")];
    let off = json!({ "rules": { "exports": "off", "types": "off", "enumMembers": "off", "namespaceMembers": "off", "duplicates": "off" } });
    let cases = [
        (json!([]), "a config that is no object"),
        (json!({ "workspaces": {} }), "config workspaces"),
        (json!({ "entry": { "a": 1 } }), "config entry"),
        (json!({ "ignoreDependencies": "a" }), "config ignoreDependencies"),
        (json!({ "ignoreWorkspaces": ["tools/gen"] }), "config ignoreWorkspaces"),
        (json!({ "syncCompilers": {} }), "config syncCompilers"),
        (json!({ "includeEntryExports": "yes" }), "config includeEntryExports"),
        (json!({ "rules": { "files": "loud" } }), "config rules"),
        (json!({ "vitest": { "setup": true } }), "config vitest"),
        (off, "config rules without exports"),
    ];
    for (index, (config, wanted)) in cases.into_iter().enumerate() {
        assert_eq!(reason(&format!("setting-{index}"), config, &entry), wanted);
    }
}

#[test]
fn reports_this_port_does_not_write_go_back() {
    let cases = [
        (
            ("package.json", r#"{"name":"fixture","knip":{}}"#),
            "knip in the manifest",
        ),
        (
            ("package.json", r#"{"name":"fixture","dependencies":{"a":"catalog:"}}"#),
            "catalogs",
        ),
        (
            ("package.json", r#"{"name":"fixture","bin":{"a":1}}"#),
            "bin of the manifest names no file",
        ),
        (
            ("package.json", r#"{"name":"fixture","workspaces":["a"]}"#),
            "a workspace with workspaces",
        ),
        (("pnpm-workspace.yaml", "packages: []\n"), "a workspace with workspaces"),
        (
            ("tsconfig.json", "{'compilerOptions':{}}"),
            "tsconfig that is not JSON with comments",
        ),
        ((".yarnrc.yml", "catalog:\n  a: 1\n"), "catalogs"),
        ((".github/CODEOWNERS", "* @owner\n"), "code owners"),
    ];
    for (index, (file, wanted)) in cases.into_iter().enumerate() {
        assert_eq!(
            reason(&format!("other-{index}"), json!({}), &[("src/index.ts", ""), file]),
            wanted
        );
    }
}

#[test]
fn calls_that_name_files_go_back_however_they_are_written() {
    let worker = "import { Worker } from 'worker_threads';\nimport path from 'path';\n\
new Worker<any>(path.join(__dirname, './b.ts'));\n";
    let sources = [
        "require?.resolve('./b');\n",
        "require/* c */.resolve('./b');\n",
        "import.meta?.resolve('./b');\n",
        "import.meta./* c */resolve('./b');\n",
        "import.meta?.glob('./*.ts');\n",
        "new URL/**/('./b.ts', import.meta.url);\n",
        worker,
    ];
    for (index, source) in sources.into_iter().enumerate() {
        let found = reason(
            &format!("call-{index}"),
            json!({}),
            &[("src/index.ts", source), ("src/b.ts", B)],
        );
        assert!(found.contains("that names a file in"), "{source}: {found}");
    }
    let outside = [
        ("src/index.ts", "import '../lib/a';\n"),
        ("lib/a.ts", sources[0]),
        ("src/b.ts", B),
    ];
    let project = json!({ "project": ["src/**/*.ts"] });
    assert!(reason("call-outside", project, &outside).starts_with("modules named by"));
}

#[test]
fn an_import_of_a_file_without_a_name_goes_back() {
    let files = [
        ("src/index.ts", "import './x/.js';\n"),
        ("src/x/.js", "import '../b';\n"),
        ("src/b.ts", B),
    ];
    assert!(reason("nameless", json!({}), &files).starts_with("a file without a name"));
}
