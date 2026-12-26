use super::{analysed, unused};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("knip-unused-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    std::fs::create_dir_all(dir.join(".git")).expect("git");
    dir
}

fn unused_files(dir: &Path, config: &Value) -> Value {
    let read = analysed(dir, config).and_then(|known| unused(&known, config));
    read.map_or_else(
        |reasons| json!({ "handBack": reasons }),
        |files| json!({ "files": files }),
    )
}

fn answer(name: &str, files: &[(&str, &str)], config: &Value) -> Value {
    let dir = workspace(name, files);
    let answer = unused_files(&dir, config);
    std::fs::remove_dir_all(&dir).expect("clean");
    answer
}

fn files_of(name: &str, files: &[(&str, &str)], config: Value) -> Value {
    answer(name, files, &config)["files"].clone()
}

const MANIFEST: &str = r#"{"name":"fixture"}"#;

// `build` (graph/build.ts) globs knip's default entry `src/{index,cli,main}.{ext}`, `walkAndAnalyze`
// (ProjectPrincipal.ts) follows the imports, and `getUnreferencedFiles` leaves what no walk reached: src/c.ts.
#[test]
fn an_unimported_project_file_is_unused() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "import { a } from './a';\nexport const x = a;\n"),
        ("src/a.ts", "import { b } from './b';\nexport const a = b;\n"),
        ("src/b.ts", "export const b = 1;\n"),
        ("src/c.ts", "export const c = 2;\n"),
    ];
    let found = answer("chain", &files, &json!({}));
    assert_eq!(found, json!({ "files": ["src/c.ts"] }));
}

// walkAndAnalyze counts `export * from` and `import()` as imports: b.ts and d.ts are reached, c.ts is not.
#[test]
fn re_exports_and_dynamic_imports_keep_files_used() {
    let files = [
        ("package.json", MANIFEST),
        (
            "src/index.ts",
            "export * from './b';\nexport const load = () => import('./d');\n",
        ),
        ("src/b.ts", "export const b = 1;\n"),
        ("src/d.ts", "export const d = 1;\n"),
        ("src/c.ts", "export const c = 2;\n"),
    ];
    assert_eq!(files_of("reexport", &files, json!({})), json!(["src/c.ts"]));
}

// IssueCollector.addFilesIssues drops a file whose absolute path matches `ignore` (prepended with the cwd).
#[test]
fn ignored_files_are_not_reported() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", "export const x = 1;\n"),
        ("src/skip.ts", "export const s = 1;\n"),
        ("src/c.ts", "export const c = 2;\n"),
    ];
    assert_eq!(
        files_of("ignore", &files, json!({ "ignore": ["src/skip.ts"] })),
        json!(["src/c.ts"])
    );
}

// `_glob` with gitignore: a gitignored file never joins the project files, so it is not reported.
#[test]
fn gitignored_files_are_not_reported() {
    let files = [
        ("package.json", MANIFEST),
        (".gitignore", "src/generated.ts\n"),
        ("src/index.ts", "export const x = 1;\n"),
        ("src/generated.ts", "export const g = 1;\n"),
        ("src/c.ts", "export const c = 2;\n"),
    ];
    assert_eq!(files_of("gitignore", &files, json!({})), json!(["src/c.ts"]));
}

// ProjectPrincipal resolves with the tsconfig `paths` (build.ts `principal.addPaths(tsConfigPaths)`), so `@/x` reaches
// src/x.ts.
#[test]
fn a_tsconfig_paths_alias_keeps_its_file_used() {
    let files = [
        ("package.json", MANIFEST),
        (
            "tsconfig.json",
            r#"{"compilerOptions":{"baseUrl":".","paths":{"@/*":["src/*"]}}}"#,
        ),
        ("src/index.ts", "import { x } from '@/x';\nexport const y = x;\n"),
        ("src/x.ts", "export const x = 1;\n"),
        ("src/c.ts", "export const c = 2;\n"),
    ];
    assert_eq!(files_of("paths", &files, json!({})), json!(["src/c.ts"]));
}

// WorkspaceWorker.runPlugins: the vitest plugin enabled by its dependency adds entry patterns for test files, and
// the entries are walked, so the test file and the helper it imports are used.
#[test]
fn plugin_entry_patterns_keep_test_files_used() {
    let manifest = r#"{"name":"fixture","devDependencies":{"vitest":"1"}}"#;
    let files = [
        ("package.json", manifest),
        ("src/index.ts", "export const x = 1;\n"),
        ("src/a.test.ts", "import { h } from './helper';\nh();\n"),
        ("src/helper.ts", "export const h = () => 1;\n"),
        ("src/c.ts", "export const c = 2;\n"),
    ];
    assert_eq!(files_of("vitest", &files, json!({})), json!(["src/c.ts"]));
}

// `getEntrySpecifiersFromManifest`: `main` and `bin` are entry files, and what they import is used.
#[test]
fn manifest_main_and_bin_keep_their_files_used() {
    let manifest = r#"{"name":"fixture","main":"./lib/main-entry.js","bin":{"tool":"bin/tool.js"}}"#;
    let files = [
        ("package.json", manifest),
        (
            "lib/main-entry.js",
            "import { u } from './util.js';\nexport const m = u;\n",
        ),
        ("lib/util.js", "export const u = 1;\n"),
        ("bin/tool.js", "console.log('tool');\n"),
        ("lib/orphan.js", "export const o = 1;\n"),
    ];
    assert_eq!(files_of("manifest", &files, json!({})), json!(["lib/orphan.js"]));
}

// An undecided plugin (bun, whose check needs the scripts parsed) is pending in `workspace_plugins`.
#[test]
fn an_undecided_plugin_is_handed_back() {
    let files = [
        ("package.json", r#"{"scripts":{"test":"bun test"}}"#),
        ("src/index.ts", ""),
    ];
    let found = answer("undecided", &files, &json!({}));
    assert_eq!(found["handBack"], json!(["undecided plugins"]));
    assert!(found.get("files").is_none());
}

// A plugin config file that cannot be read from here is pending in its plugin.
#[test]
fn a_plugin_config_file_is_handed_back() {
    let manifest = r#"{"name":"fixture","devDependencies":{"vitest":"1"}}"#;
    let files = [
        ("package.json", manifest),
        ("vitest.config.ts", ""),
        ("src/index.ts", ""),
    ];
    let found = answer("vitest-config", &files, &json!({}));
    let reasons = found["handBack"].as_array().expect("reasons");
    assert!(reasons.contains(&json!("vitest: config file vitest.config.ts")));
}

#[test]
fn workspaces_are_handed_back() {
    let files = [("package.json", MANIFEST), ("src/index.ts", "")];
    let found = answer("workspaces", &files, &json!({ "workspaces": { "packages/*": {} } }));
    assert_eq!(found["handBack"], json!(["workspaces"]));
}

// Declaration files are entries or ambient in knip's analysis, which this port does not follow.
#[test]
fn declaration_files_are_handed_back() {
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", ""),
        ("src/types.d.ts", "export {};\n"),
    ];
    assert_eq!(
        answer("declarations", &files, &json!({}))["handBack"],
        json!(["declaration files"])
    );
}

// `child_process` calls and shell scripts name entry files: a path below `__dirname` and the scripts of a command.
#[test]
fn files_that_calls_run_are_used() {
    let index = "import { execFile, fork } from 'child_process';\nimport { join } from 'path';
fork(join(__dirname, 'worker.ts'));\nexecFile('node', ['./job.ts', '--all']);\nawait $`node ./shell.ts`;\n";
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", index),
        ("src/worker.ts", "import './deep';\n"),
        ("src/deep.ts", ""),
        ("src/job.ts", ""),
        ("src/shell.ts", ""),
        ("src/unused.ts", ""),
    ];
    assert_eq!(files_of("calls", &files, json!({})), json!(["src/unused.ts"]));
}

// `register` matters only in a file that imports `module`; a method of that name next to the word is no reason to stop.
#[test]
fn only_a_file_that_imports_module_registers_hooks() {
    let plain = [
        ("package.json", MANIFEST),
        (
            "src/index.ts",
            "export const module = { register(env) { env.register(1); } };\n",
        ),
    ];
    assert_eq!(answer("register-plain", &plain, &json!({})), json!({ "files": [] }));
    let hooks = [
        ("package.json", MANIFEST),
        (
            "src/index.ts",
            "import { register } from 'node:module';\nregister('./hooks.mjs', import.meta.url);\n",
        ),
    ];
    let reason = answer("register-hooks", &hooks, &json!({}))["handBack"][0].clone();
    assert!(
        reason.as_str().is_some_and(|text| text.starts_with("module register")),
        "{reason}"
    );
}

// An `import()` type in any block comment, and a file whose exports knip has to read, send the workspace back.
#[test]
fn files_the_port_reads_in_part_go_back() {
    let cases = [
        (
            "comment",
            "src/a.ts",
            "const a = /** @type {import('./b').T} */ (y);\n",
            "import type in a comment",
        ),
        (
            "commonjs",
            "src/a.js",
            "module.exports = 1;\n$ `node ./b.ts`;\n",
            "CommonJS exports",
        ),
        ("url", "src/a.ts", "new URL ('./b.ts', import.meta.url);\n", "URL entry"),
    ];
    for (name, file, text, reason) in cases {
        let index = format!(
            "import '{}';\n// import('./c')\n",
            file.replace("src/a", "./a").replace(".ts", "")
        );
        let files = [
            ("package.json", MANIFEST),
            ("src/index.ts", &index),
            (file, text),
            ("src/b.ts", ""),
        ];
        let found = answer(name, &files, &json!({}));
        assert!(
            found["handBack"][0]
                .as_str()
                .is_some_and(|text| text.starts_with(reason)),
            "{name}: {found}"
        );
    }
}

// A file outside the project that a call makes an entry is read whole only from then on; when another file imports it
// too, the order decides.
#[test]
fn an_entry_of_a_call_outside_the_project_that_is_imported_goes_back() {
    let index = "import { fork } from 'child_process';\nimport { join } from 'path';
import './a';\nfork(join(__dirname, '../lib/job.ts'));\n";
    let files = [
        ("package.json", MANIFEST),
        ("src/index.ts", index),
        ("src/a.ts", "import '../lib/job';\n"),
        ("lib/job.ts", ""),
    ];
    let found = answer("call-outside", &files, &json!({ "project": ["src/**"] }));
    assert!(
        found["handBack"][0]
            .as_str()
            .is_some_and(|text| text.ends_with("and imported")),
        "{found}"
    );
}
